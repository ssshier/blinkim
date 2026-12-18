use blink_core::{BlinkError, BlinkResult, TotpAlgorithm};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use ring::hmac;

const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

const URI_COMPONENT_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b'/')
    .add(b':')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// Parsed components of an `otpauth://totp/...` URI.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedOtpAuth {
    pub issuer: String,
    pub account: String,
    pub secret: Vec<u8>,
    pub algorithm: TotpAlgorithm,
    pub digits: u8,
    pub period: u32,
}

impl std::fmt::Debug for ParsedOtpAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParsedOtpAuth")
            .field("issuer", &self.issuer)
            .field("account", &self.account)
            .field("secret", &"<redacted>")
            .field("algorithm", &self.algorithm)
            .field("digits", &self.digits)
            .field("period", &self.period)
            .finish()
    }
}

/// Decode an RFC 4648 Base32 secret (case-insensitive, ignores spaces and hyphens, optional `=` padding).
pub fn decode_base32(input: &str) -> BlinkResult<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'-')
        .map(|b| b.to_ascii_uppercase())
        .collect();

    if cleaned.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret cannot be empty".to_string(),
        ));
    }

    let unpadded = match cleaned.iter().position(|&b| b == b'=') {
        Some(idx) => {
            if cleaned[idx..].iter().any(|&b| b != b'=') {
                return Err(BlinkError::InvalidArgument(
                    "invalid Base32 padding in TOTP secret".to_string(),
                ));
            }
            &cleaned[..idx]
        }
        None => &cleaned[..],
    };

    if unpadded.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret cannot be empty".to_string(),
        ));
    }

    if matches!(unpadded.len() % 8, 1 | 3 | 6) {
        return Err(BlinkError::InvalidArgument(
            "invalid Base32 length in TOTP secret".to_string(),
        ));
    }

    let mut out = Vec::with_capacity((unpadded.len() * 5) / 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;

    for &byte in unpadded {
        let val = match byte {
            b'A'..=b'Z' => (byte - b'A') as u32,
            b'2'..=b'7' => (byte - b'2' + 26) as u32,
            _ => {
                return Err(BlinkError::InvalidArgument(
                    "invalid Base32 character in TOTP secret".to_string(),
                ));
            }
        };
        buffer = (buffer << 5) | val;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }

    if out.is_empty() || out.len() > 256 {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret length out of supported range".to_string(),
        ));
    }

    Ok(out)
}

/// Encode raw secret bytes as unpadded uppercase RFC 4648 Base32.
pub fn encode_base32(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &b in bytes {
        buffer = (buffer << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

/// Validate TOTP parameters (`digits` in `{6, 8}`, `period` in `5..=300`, non-empty secret).
pub fn validate_totp_params(secret: &[u8], digits: u8, period: u32) -> BlinkResult<()> {
    if secret.is_empty() || secret.len() > 256 {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret length out of supported range".to_string(),
        ));
    }
    if digits != 6 && digits != 8 {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported TOTP digits: {digits} (expected 6 or 8)"
        )));
    }
    if !(5..=300).contains(&period) {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported TOTP period: {period} (expected 5..=300 seconds)"
        )));
    }
    Ok(())
}

/// Parse an `otpauth://totp/...` URI into normalized components.
pub fn parse_otpauth_uri(uri: &str) -> BlinkResult<ParsedOtpAuth> {
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "empty otpauth URI".to_string(),
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("otpauth-migration://") {
        return Err(BlinkError::InvalidArgument(
            "otpauth-migration batch export is not supported yet; scan a single account QR code"
                .to_string(),
        ));
    }
    if !lower.starts_with("otpauth://") {
        return Err(BlinkError::InvalidArgument(
            "QR code is not a valid otpauth URI".to_string(),
        ));
    }

    let rest = &trimmed["otpauth://".len()..];
    let (kind, after_kind) = rest.split_once('/').ok_or_else(|| {
        BlinkError::InvalidArgument("malformed otpauth URI: missing label".to_string())
    })?;

    if kind.eq_ignore_ascii_case("hotp") {
        return Err(BlinkError::InvalidArgument(
            "HOTP counter-based tokens are not supported; only TOTP is supported".to_string(),
        ));
    }
    if !kind.eq_ignore_ascii_case("totp") {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported otpauth type: {kind}"
        )));
    }

    let (label_raw, query_raw) = after_kind.split_once('?').ok_or_else(|| {
        BlinkError::InvalidArgument("malformed otpauth URI: missing query parameters".to_string())
    })?;

    let label_decoded = percent_decode_str(label_raw)
        .decode_utf8()
        .map_err(|_| BlinkError::InvalidArgument("invalid UTF-8 in otpauth label".to_string()))?;

    let (label_issuer, account) = match label_decoded.split_once(':') {
        Some((iss, acc)) => (iss.trim().to_string(), acc.trim().to_string()),
        None => (String::new(), label_decoded.trim().to_string()),
    };

    let mut secret_raw: Option<String> = None;
    let mut query_issuer: Option<String> = None;
    let mut algorithm = TotpAlgorithm::Sha1;
    let mut digits: u8 = 6;
    let mut period: u32 = 30;

    for pair in query_raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k_raw, v_raw) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode_str(k_raw)
            .decode_utf8()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match key.as_str() {
            "secret" => {
                let decoded = percent_decode_str(v_raw).decode_utf8().map_err(|_| {
                    BlinkError::InvalidArgument("invalid UTF-8 in TOTP secret".to_string())
                })?;
                secret_raw = Some(decoded.into_owned());
            }
            "issuer" => {
                let normalized = v_raw.replace('+', "%20");
                let decoded = percent_decode_str(&normalized)
                    .decode_utf8()
                    .map_err(|_| {
                        BlinkError::InvalidArgument("invalid UTF-8 in TOTP issuer".to_string())
                    })?;
                let trimmed_iss = decoded.trim();
                if !trimmed_iss.is_empty() {
                    query_issuer = Some(trimmed_iss.to_string());
                }
            }
            "algorithm" => {
                let decoded = percent_decode_str(v_raw).decode_utf8().map_err(|_| {
                    BlinkError::InvalidArgument("invalid UTF-8 in TOTP algorithm".to_string())
                })?;
                algorithm = TotpAlgorithm::parse_label(&decoded)?;
            }
            "digits" => {
                let decoded = percent_decode_str(v_raw).decode_utf8().map_err(|_| {
                    BlinkError::InvalidArgument("invalid UTF-8 in TOTP digits".to_string())
                })?;
                digits = decoded.trim().parse::<u8>().map_err(|_| {
                    BlinkError::InvalidArgument(format!("invalid TOTP digits: {decoded}"))
                })?;
            }
            "period" => {
                let decoded = percent_decode_str(v_raw).decode_utf8().map_err(|_| {
                    BlinkError::InvalidArgument("invalid UTF-8 in TOTP period".to_string())
                })?;
                period = decoded.trim().parse::<u32>().map_err(|_| {
                    BlinkError::InvalidArgument(format!("invalid TOTP period: {decoded}"))
                })?;
            }
            _ => {}
        }
    }

    let secret_str = secret_raw.ok_or_else(|| {
        BlinkError::InvalidArgument("otpauth URI is missing secret parameter".to_string())
    })?;
    let secret = decode_base32(&secret_str)?;
    validate_totp_params(&secret, digits, period)?;

    let issuer = query_issuer.unwrap_or(label_issuer);

    Ok(ParsedOtpAuth {
        issuer,
        account,
        secret,
        algorithm,
        digits,
        period,
    })
}

/// Format normalized TOTP fields as a standard `otpauth://totp/...` URI.
pub fn format_otpauth_uri(
    issuer: &str,
    account: &str,
    secret: &[u8],
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u32,
) -> BlinkResult<String> {
    validate_totp_params(secret, digits, period)?;
    let enc_account = utf8_percent_encode(account.trim(), URI_COMPONENT_ENCODE_SET);
    let label = if issuer.trim().is_empty() {
        enc_account.to_string()
    } else {
        let enc_issuer = utf8_percent_encode(issuer.trim(), URI_COMPONENT_ENCODE_SET);
        format!("{enc_issuer}:{enc_account}")
    };
    let secret_b32 = encode_base32(secret);
    let mut uri = format!("otpauth://totp/{label}?secret={secret_b32}");
    if !issuer.trim().is_empty() {
        let enc_issuer = utf8_percent_encode(issuer.trim(), URI_COMPONENT_ENCODE_SET);
        uri.push_str(&format!("&issuer={enc_issuer}"));
    }
    if algorithm != TotpAlgorithm::Sha1 {
        uri.push_str(&format!("&algorithm={}", algorithm.as_str()));
    }
    if digits != 6 {
        uri.push_str(&format!("&digits={digits}"));
    }
    if period != 30 {
        uri.push_str(&format!("&period={period}"));
    }
    Ok(uri)
}

/// Compute a stable domain-separated fingerprint to detect duplicate TOTP secrets without leaking them.
pub fn totp_secret_fingerprint(
    secret: &[u8],
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u32,
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"blinkim.totp.secret.fp.v1");
    hasher.update(&[algorithm as u8, digits]);
    hasher.update(&period.to_be_bytes());
    hasher.update(secret);
    *hasher.finalize().as_bytes()
}

fn generate_hotp(secret: &[u8], algorithm: TotpAlgorithm, digits: u8, counter: u64) -> String {
    let ring_alg = match algorithm {
        TotpAlgorithm::Sha1 => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        TotpAlgorithm::Sha256 => hmac::HMAC_SHA256,
        TotpAlgorithm::Sha512 => hmac::HMAC_SHA512,
    };
    let key = hmac::Key::new(ring_alg, secret);
    let tag = hmac::sign(&key, &counter.to_be_bytes());
    let digest = tag.as_ref();
    let offset = (digest[digest.len() - 1] & 0x0f) as usize;
    let bin_code = ((digest[offset] as u32 & 0x7f) << 24)
        | ((digest[offset + 1] as u32) << 16)
        | ((digest[offset + 2] as u32) << 8)
        | (digest[offset + 3] as u32);
    let modulo = 10u32.pow(digits as u32);
    format!("{:0width$}", bin_code % modulo, width = digits as usize)
}

/// Generate a single RFC 6238 TOTP code at `unix_secs`.
pub fn generate_totp(
    secret: &[u8],
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u32,
    unix_secs: u64,
) -> BlinkResult<String> {
    validate_totp_params(secret, digits, period)?;
    let counter = unix_secs / period as u64;
    Ok(generate_hotp(secret, algorithm, digits, counter))
}

/// Compute `(current_code, next_code, remaining_secs)` for `unix_secs` (`remaining_secs` in `1..=period`).
pub fn totp_window(
    secret: &[u8],
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u32,
    unix_secs: u64,
) -> BlinkResult<(String, String, u32)> {
    validate_totp_params(secret, digits, period)?;
    let period_u64 = period as u64;
    let counter = unix_secs / period_u64;
    let elapsed = (unix_secs % period_u64) as u32;
    let remaining = period - elapsed;
    let current = generate_hotp(secret, algorithm, digits, counter);
    let next = generate_hotp(secret, algorithm, digits, counter.saturating_add(1));
    Ok((current, next, remaining))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_appendix_b_vectors() {
        let s1 = b"12345678901234567890";
        let s256 = b"12345678901234567890123456789012";
        let s512 = b"1234567890123456789012345678901234567890123456789012345678901234";

        let cases = [
            (59u64, "94287082", "46119246", "90693936"),
            (1_111_111_109, "07081804", "68084774", "25091201"),
            (1_111_111_111, "14050471", "67062674", "99943326"),
            (1_234_567_890, "89005924", "91819424", "93441116"),
            (2_000_000_000, "69279037", "90698825", "38618901"),
            (20_000_000_000, "65353130", "77737706", "47863826"),
        ];

        for (ts, e1, e256, e512) in cases {
            assert_eq!(generate_totp(s1, TotpAlgorithm::Sha1, 8, 30, ts).unwrap(), e1);
            assert_eq!(
                generate_totp(s256, TotpAlgorithm::Sha256, 8, 30, ts).unwrap(),
                e256
            );
            assert_eq!(
                generate_totp(s512, TotpAlgorithm::Sha512, 8, 30, ts).unwrap(),
                e512
            );
        }
    }

    #[test]
    fn base32_roundtrip_and_normalization() {
        let decoded = decode_base32("jbsw-y3dp fqqho33snrscc===").unwrap();
        assert_eq!(decoded, b"Hello, world!");
        assert_eq!(encode_base32(&decoded), "JBSWY3DPFQQHO33SNRSCC");

        assert!(decode_base32("").is_err());
        assert!(decode_base32("   ").is_err());
        assert!(decode_base32("A").is_err());
        assert!(decode_base32("INVALID1890").is_err());
        assert!(decode_base32("JB=SWY3DP").is_err());
    }

    #[test]
    fn parse_otpauth_variants_and_errors() {
        let uri = "otpauth://totp/GitHub%20Corp:alice%2Bdev%40acme.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub+Corp&algorithm=SHA256&digits=8&period=60";
        let parsed = parse_otpauth_uri(uri).unwrap();
        assert_eq!(parsed.issuer, "GitHub Corp");
        assert_eq!(parsed.account, "alice+dev@acme.test");
        assert_eq!(parsed.algorithm, TotpAlgorithm::Sha256);
        assert_eq!(parsed.digits, 8);
        assert_eq!(parsed.period, 60);
        assert_eq!(parsed.secret, b"12345678901234567890");

        let minimal = parse_otpauth_uri("otpauth://totp/alice@acme.test?secret=JBSWY3DPEHPK3PXP")
            .unwrap();
        assert_eq!(minimal.issuer, "");
        assert_eq!(minimal.account, "alice@acme.test");
        assert_eq!(minimal.algorithm, TotpAlgorithm::Sha1);
        assert_eq!(minimal.digits, 6);
        assert_eq!(minimal.period, 30);

        let err_mig = parse_otpauth_uri("otpauth-migration://offline?data=abc").unwrap_err();
        assert!(err_mig.to_string().contains("otpauth-migration"));

        let err_hotp =
            parse_otpauth_uri("otpauth://hotp/Test:a?secret=JBSWY3DPEHPK3PXP&counter=1")
                .unwrap_err();
        assert!(err_hotp.to_string().contains("HOTP"));

        assert!(parse_otpauth_uri("not-an-otp-uri").is_err());
        assert!(parse_otpauth_uri("otpauth://totp/NoSecret").is_err());
        assert!(parse_otpauth_uri("otpauth://totp/A?secret=JBSWY3DPEHPK3PXP&period=0").is_err());
        assert!(parse_otpauth_uri("otpauth://totp/A?secret=JBSWY3DPEHPK3PXP&digits=7").is_err());
    }

    #[test]
    fn window_remaining_and_next_code() {
        let s1 = b"12345678901234567890";
        let (cur, next, rem) = totp_window(s1, TotpAlgorithm::Sha1, 8, 30, 59).unwrap();
        assert_eq!(cur, "94287082");
        assert_eq!(rem, 1);
        assert_eq!(
            next,
            generate_totp(s1, TotpAlgorithm::Sha1, 8, 30, 60).unwrap()
        );

        let (_, _, rem_start) = totp_window(s1, TotpAlgorithm::Sha1, 8, 30, 60).unwrap();
        assert_eq!(rem_start, 30);
    }

    #[test]
    fn format_roundtrip_and_fingerprint() {
        let secret = b"12345678901234567890";
        let uri = format_otpauth_uri(
            "Acme Labs",
            "user@acme.test",
            secret,
            TotpAlgorithm::Sha512,
            8,
            60,
        )
        .unwrap();
        let parsed = parse_otpauth_uri(&uri).unwrap();
        assert_eq!(parsed.issuer, "Acme Labs");
        assert_eq!(parsed.account, "user@acme.test");
        assert_eq!(parsed.secret, secret);
        assert_eq!(parsed.algorithm, TotpAlgorithm::Sha512);
        assert_eq!(parsed.digits, 8);
        assert_eq!(parsed.period, 60);

        let fp1 = totp_secret_fingerprint(secret, TotpAlgorithm::Sha1, 6, 30);
        let fp2 = totp_secret_fingerprint(secret, TotpAlgorithm::Sha256, 6, 30);
        assert_ne!(fp1, fp2);
    }
}
