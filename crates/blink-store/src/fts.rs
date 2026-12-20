use crate::crypto_seal::open_bytes_with_cipher;
use crate::BlinkStore;
use blink_core::{BlinkError, BlinkResult, ConversationId, HlcTimestamp, MessageBody, MessageId, SearchHit};
use chacha20poly1305::ChaCha20Poly1305;
use rusqlite::{params, Connection};
use std::collections::HashMap;

pub(crate) const ASYNC_FTS_THRESHOLD: i64 = 5_000;

fn is_cjk_char(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x309F // Hiragana
        | 0x30A0..=0x30FF // Katakana
        | 0x3400..=0x4DBF // CJK Unified Ideographs Extension A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xAC00..=0xD7AF // Hangul Syllables
        | 0xF900..=0xFAFF // CJK Compatibility Ideographs
    )
}

/// Build an auxiliary CJK bigram + unigram + separated-ASCII token string for FTS5 indexing.
/// Returns an empty string immediately for pure ASCII text so ASCII indexing incurs zero overhead.
fn build_cjk_index_tokens(text: &str) -> String {
    if text.is_ascii() || !text.chars().any(is_cjk_char) {
        return String::new();
    }
    let mut out = String::with_capacity(text.len() * 2);
    let mut cjk_run: Vec<char> = Vec::new();
    let mut ascii_run = String::new();
    let mut unigrams: Vec<char> = Vec::new();

    let flush_cjk = |run: &mut Vec<char>, out: &mut String, unigrams: &mut Vec<char>| {
        if run.is_empty() {
            return;
        }
        if run.len() >= 2 {
            for pair in run.windows(2) {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push(pair[0]);
                out.push(pair[1]);
            }
        }
        unigrams.extend(run.iter().copied());
        run.clear();
    };
    let flush_ascii = |run: &mut String, out: &mut String| {
        if run.is_empty() {
            return;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(run);
        run.clear();
    };

    for ch in text.chars() {
        if is_cjk_char(ch) {
            flush_ascii(&mut ascii_run, &mut out);
            cjk_run.push(ch);
        } else if ch.is_alphanumeric() {
            flush_cjk(&mut cjk_run, &mut out, &mut unigrams);
            ascii_run.push(ch);
        } else {
            flush_cjk(&mut cjk_run, &mut out, &mut unigrams);
            flush_ascii(&mut ascii_run, &mut out);
        }
    }
    flush_cjk(&mut cjk_run, &mut out, &mut unigrams);
    flush_ascii(&mut ascii_run, &mut out);

    // Append unigrams after ordered bigrams so single-character CJK queries match
    // without breaking adjacent bigram phrase ordering.
    for ch in unigrams {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Convert a query containing CJK characters into an FTS5 MATCH expression over `cjk_tokens`.
fn build_cjk_fts_query(query: &str) -> Option<String> {
    if query.is_ascii() || !query.chars().any(is_cjk_char) {
        return None;
    }
    let mut clauses: Vec<String> = Vec::new();
    let mut cjk_run: Vec<char> = Vec::new();
    let mut ascii_run = String::new();

    let flush_cjk = |run: &mut Vec<char>, clauses: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        if run.len() == 1 {
            clauses.push(format!("cjk_tokens:\"{}\"", run[0]));
        } else {
            let mut phrase = String::new();
            for (idx, pair) in run.windows(2).enumerate() {
                if idx > 0 {
                    phrase.push(' ');
                }
                phrase.push(pair[0]);
                phrase.push(pair[1]);
            }
            clauses.push(format!("cjk_tokens:\"{phrase}\""));
        }
        run.clear();
    };
    let flush_ascii = |run: &mut String, clauses: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        let escaped = run.replace('"', "\"\"");
        clauses.push(format!("cjk_tokens:\"{escaped}\""));
        run.clear();
    };

    for ch in query.chars() {
        if is_cjk_char(ch) {
            flush_ascii(&mut ascii_run, &mut clauses);
            cjk_run.push(ch);
        } else if ch.is_alphanumeric() {
            flush_cjk(&mut cjk_run, &mut clauses);
            ascii_run.push(ch);
        } else {
            flush_cjk(&mut cjk_run, &mut clauses);
            flush_ascii(&mut ascii_run, &mut clauses);
        }
    }
    flush_cjk(&mut cjk_run, &mut clauses);
    flush_ascii(&mut ascii_run, &mut clauses);

    if clauses.is_empty() {
        None
    } else {
        Some(clauses.join(" AND "))
    }
}

pub(crate) enum FtsPendingOp {
    Insert {
        msg_id: [u8; 16],
        conv_id: [u8; 32],
        plain_text: String,
    },
    DeleteMsg([u8; 16]),
    DeleteConv([u8; 32]),
}

pub(crate) struct FtsState {
    pub(crate) conn: Connection,
    pub(crate) ready: bool,
    pub(crate) pending: Vec<FtsPendingOp>,
}

impl FtsState {
    pub(crate) fn apply_op(&self, op: FtsPendingOp) {
        match op {
            FtsPendingOp::Insert {
                msg_id,
                conv_id,
                plain_text,
            } => {
                if let Ok(mut stmt) = self
                    .conn
                    .prepare_cached("DELETE FROM messages_fts WHERE msg_id = ?1")
                {
                    let _ = stmt.execute(params![msg_id.as_slice()]);
                }
                let cjk_tokens = build_cjk_index_tokens(&plain_text);
                if let Ok(mut stmt) = self.conn.prepare_cached(
                    "INSERT INTO messages_fts (msg_id, conv_id, plain_text, cjk_tokens) VALUES (?1, ?2, ?3, ?4)",
                ) {
                    let _ = stmt.execute(params![
                        msg_id.as_slice(),
                        conv_id.as_slice(),
                        plain_text,
                        cjk_tokens
                    ]);
                }
            }
            FtsPendingOp::DeleteMsg(msg_id) => {
                if let Ok(mut stmt) = self
                    .conn
                    .prepare_cached("DELETE FROM messages_fts WHERE msg_id = ?1")
                {
                    let _ = stmt.execute(params![msg_id.as_slice()]);
                }
            }
            FtsPendingOp::DeleteConv(conv_id) => {
                if let Ok(mut stmt) = self
                    .conn
                    .prepare_cached("DELETE FROM messages_fts WHERE conv_id = ?1")
                {
                    let _ = stmt.execute(params![conv_id.as_slice()]);
                }
            }
        }
    }
}

impl BlinkStore {
    pub(crate) fn hydrate_fts_from_conn(
        src: &Connection,
        fts_conn: &mut Connection,
        cipher: Option<&ChaCha20Poly1305>,
    ) -> BlinkResult<()> {
        let fts_tx = fts_conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        {
            let mut fts_stmt = fts_tx
                .prepare("INSERT INTO messages_fts (msg_id, conv_id, plain_text, cjk_tokens) VALUES (?1, ?2, ?3, ?4)")
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut stmt = src
                .prepare("SELECT msg_id, conv_id, body_blob FROM messages WHERE deleted_at IS NULL")
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let mid_b: Vec<u8> = row.get(0)?;
                    let cid_b: Vec<u8> = row.get(1)?;
                    let raw_body: Vec<u8> = row.get(2)?;
                    Ok((mid_b, cid_b, raw_body))
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            for r in rows {
                let (mid_b, cid_b, raw_body) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
                let Some(plain) = open_bytes_with_cipher(cipher, &raw_body) else {
                    continue;
                };
                if let Ok(body) = serde_json::from_slice::<MessageBody>(&plain) {
                    if !matches!(body, MessageBody::Recalled) {
                        let text = body.plain_text();
                        let cjk = build_cjk_index_tokens(&text);
                        let _ = fts_stmt.execute(params![mid_b, cid_b, text, cjk]);
                    }
                }
            }
        }
        fts_tx
            .commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }


    pub fn search_messages(&self, query: &str, limit: u32) -> BlinkResult<Vec<SearchHit>> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        // Wait for async hydration if needed, then query FTS5 and release before locking `conn`.
        let raw_hits: Vec<(MessageId, ConversationId, String)> = {
            let (lock, cvar) = &*self.fts;
            let mut state = lock.lock();
            while !state.ready {
                cvar.wait(&mut state);
            }
            let mut stmt = state
                .conn
                .prepare_cached(
                    "SELECT f.msg_id, f.conv_id, snippet(messages_fts, 2, '[', ']', '...', 12)
                     FROM messages_fts f
                     WHERE messages_fts MATCH ?1
                     LIMIT ?2",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let run_query = |stmt: &mut rusqlite::CachedStatement<'_>, expr: &str| {
                let rows = stmt.query_map(params![expr, limit as i64], |row| {
                    Ok((
                        row.get::<_, Vec<u8>>(0)?,
                        row.get::<_, Vec<u8>>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })?;
                rows.collect::<rusqlite::Result<Vec<_>>>()
            };
            let matched = if let Some(cjk_expr) = build_cjk_fts_query(q) {
                run_query(&mut stmt, &cjk_expr)
                    .map_err(|e| BlinkError::Storage(e.to_string()))?
            } else {
                match run_query(&mut stmt, q) {
                    Ok(v) => v,
                    Err(_) => {
                        let escaped = format!("\"{}\"", q.replace('"', "\"\""));
                        run_query(&mut stmt, &escaped)
                            .map_err(|e| BlinkError::Storage(e.to_string()))?
                    }
                }
            };
            matched
                .into_iter()
                .filter_map(|(mid_b, cid_b, snippet)| {
                    let msg_id = MessageId::from_slice(&mid_b).ok()?;
                    let conv_id = ConversationId::from_slice(&cid_b).ok()?;
                    Some((msg_id, conv_id, snippet))
                })
                .collect()
        };
        if raw_hits.is_empty() {
            return Ok(Vec::new());
        }
        let mut hlc_map: HashMap<MessageId, u64> = HashMap::with_capacity(raw_hits.len());
        {
            let conn = self.conn.lock();
            for chunk in raw_hits.chunks(500) {
                let placeholders = vec!["?"; chunk.len()].join(",");
                let sql = format!("SELECT msg_id, hlc_ts FROM messages WHERE msg_id IN ({placeholders})");
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                let slices: Vec<&[u8]> = chunk.iter().map(|(mid, _, _)| mid.as_bytes().as_slice()).collect();
                let bind: Vec<&dyn rusqlite::ToSql> = slices.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
                if let Ok(rows) = stmt.query_map(bind.as_slice(), |r| {
                    let mid_b: Vec<u8> = r.get(0)?;
                    let hlc: i64 = r.get(1)?;
                    Ok((mid_b, hlc as u64))
                }) {
                    for (mid_b, hlc) in rows.flatten() {
                        if let Ok(mid) = MessageId::from_slice(&mid_b) {
                            hlc_map.insert(mid, hlc);
                        }
                    }
                };
            }
        }
        Ok(raw_hits
            .into_iter()
            .map(|(msg_id, conv_id, snippet)| SearchHit {
                hlc_ts: HlcTimestamp(hlc_map.get(&msg_id).copied().unwrap_or(0)),
                msg_id,
                conv_id,
                snippet,
            })
            .collect())
    }

}
