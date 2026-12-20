//! Standard `otpauth://totp/...` URI parser and formatter.

use blink_core::{BlinkError, BlinkResult, TotpAlgorithm};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

use super::{decode_base32, encode_base32, validate_totp_params, ParsedOtpAuth};

pub(super) const URI_COMPONENT_ENCODE_SET: &AsciiSet = &CONTROLS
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
