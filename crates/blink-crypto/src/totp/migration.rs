//! Google Authenticator `otpauth-migration://offline?data=...` protobuf decoder.

use blink_core::{BlinkError, BlinkResult, TotpAlgorithm};
use percent_encoding::percent_decode_str;

use super::{validate_totp_params, ParsedOtpAuth};

fn decode_base64_flexible(input: &str) -> BlinkResult<Vec<u8>> {
    let mut clean: Vec<u8> = Vec::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'+' | b'/' | b'-' | b'_' | b'=' => {
                clean.push(b)
            }
            b' ' | b'\t' | b'\r' | b'\n' => {}
            _ => {
                return Err(BlinkError::InvalidArgument(
                    "invalid Base64 character in migration payload".into(),
                ));
            }
        }
    }
    while clean.last() == Some(&b'=') {
        clean.pop();
    }
    if clean.is_empty() || clean.len() % 4 == 1 {
        return Err(BlinkError::InvalidArgument(
            "invalid Base64 length in migration payload".into(),
        ));
    }
    let val = |c: u8| -> BlinkResult<u32> {
        match c {
            b'A'..=b'Z' => Ok((c - b'A') as u32),
            b'a'..=b'z' => Ok((c - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((c - b'0' + 52) as u32),
            b'+' | b'-' => Ok(62),
            b'/' | b'_' => Ok(63),
            _ => Err(BlinkError::InvalidArgument(
                "invalid Base64 padding in migration payload".into(),
            )),
        }
    };
    let mut out = Vec::with_capacity((clean.len() * 3) / 4);
    let mut i = 0usize;
    while i < clean.len() {
        let rem = clean.len() - i;
        let a = val(clean[i])?;
        let b = val(clean[i + 1])?;
        out.push(((a << 2) | (b >> 4)) as u8);
        if rem >= 3 {
            let c = val(clean[i + 2])?;
            out.push((((b & 0x0f) << 4) | (c >> 2)) as u8);
            if rem >= 4 {
                let d = val(clean[i + 3])?;
                out.push((((c & 0x03) << 6) | d) as u8);
            }
        }
        i += 4;
    }
    Ok(out)
}

fn read_pb_varint(buf: &[u8], pos: &mut usize) -> BlinkResult<u64> {
    let mut result = 0u64;
    let mut shift = 0u32;
    loop {
        if *pos >= buf.len() || shift >= 64 {
            return Err(BlinkError::InvalidArgument(
                "malformed protobuf varint in migration payload".into(),
            ));
        }
        let byte = buf[*pos];
        *pos += 1;
        result |= ((byte & 0x7f) as u64) << shift;
        if (byte & 0x80) == 0 {
            return Ok(result);
        }
        shift += 7;
    }
}

fn skip_pb_field(buf: &[u8], pos: &mut usize, wire_type: u64) -> BlinkResult<()> {
    match wire_type {
        0 => {
            let _ = read_pb_varint(buf, pos)?;
            Ok(())
        }
        1 => {
            if *pos + 8 > buf.len() {
                return Err(BlinkError::InvalidArgument(
                    "truncated protobuf 64-bit field".into(),
                ));
            }
            *pos += 8;
            Ok(())
        }
        2 => {
            let len = read_pb_varint(buf, pos)? as usize;
            if *pos + len > buf.len() {
                return Err(BlinkError::InvalidArgument(
                    "truncated protobuf bytes field".into(),
                ));
            }
            *pos += len;
            Ok(())
        }
        5 => {
            if *pos + 4 > buf.len() {
                return Err(BlinkError::InvalidArgument(
                    "truncated protobuf 32-bit field".into(),
                ));
            }
            *pos += 4;
            Ok(())
        }
        _ => Err(BlinkError::InvalidArgument(format!(
            "unsupported protobuf wire type: {wire_type}"
        ))),
    }
}

fn parse_otp_parameters_pb(buf: &[u8]) -> BlinkResult<Option<ParsedOtpAuth>> {
    let mut pos = 0usize;
    let mut secret: Vec<u8> = Vec::new();
    let mut name = String::new();
    let mut issuer = String::new();
    let mut algorithm = TotpAlgorithm::Sha1;
    let mut digits: u8 = 6;
    let mut otp_type: u64 = 2; // default TOTP

    while pos < buf.len() {
        let tag = read_pb_varint(buf, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match (field_num, wire_type) {
            (1, 2) => {
                let len = read_pb_varint(buf, &mut pos)? as usize;
                if pos + len > buf.len() {
                    return Err(BlinkError::InvalidArgument("truncated secret field".into()));
                }
                secret = buf[pos..pos + len].to_vec();
                pos += len;
            }
            (2, 2) => {
                let len = read_pb_varint(buf, &mut pos)? as usize;
                if pos + len > buf.len() {
                    return Err(BlinkError::InvalidArgument("truncated name field".into()));
                }
                name = String::from_utf8(buf[pos..pos + len].to_vec()).map_err(|_| {
                    BlinkError::InvalidArgument("invalid UTF-8 in migration name".into())
                })?;
                pos += len;
            }
            (3, 2) => {
                let len = read_pb_varint(buf, &mut pos)? as usize;
                if pos + len > buf.len() {
                    return Err(BlinkError::InvalidArgument("truncated issuer field".into()));
                }
                issuer = String::from_utf8(buf[pos..pos + len].to_vec()).map_err(|_| {
                    BlinkError::InvalidArgument("invalid UTF-8 in migration issuer".into())
                })?;
                pos += len;
            }
            (4, 0) => {
                algorithm = match read_pb_varint(buf, &mut pos)? {
                    0 | 1 => TotpAlgorithm::Sha1,
                    2 => TotpAlgorithm::Sha256,
                    3 => TotpAlgorithm::Sha512,
                    other => {
                        return Err(BlinkError::InvalidArgument(format!(
                            "unsupported Google Authenticator algorithm enum: {other}"
                        )));
                    }
                };
            }
            (5, 0) => {
                digits = match read_pb_varint(buf, &mut pos)? {
                    0 | 1 => 6,
                    2 => 8,
                    other => {
                        return Err(BlinkError::InvalidArgument(format!(
                            "unsupported Google Authenticator digits enum: {other}"
                        )));
                    }
                };
            }
            (6, 0) => {
                otp_type = read_pb_varint(buf, &mut pos)?;
            }
            _ => skip_pb_field(buf, &mut pos, wire_type)?,
        }
    }

    // 1 = HOTP (skip), 0/2 = TOTP.
    if otp_type == 1 {
        return Ok(None);
    }
    validate_totp_params(&secret, digits, 30)?;
    let (label_issuer, account) = match name.split_once(':') {
        Some((iss, acc)) => (iss.trim().to_string(), acc.trim().to_string()),
        None => (String::new(), name.trim().to_string()),
    };
    let final_issuer = if issuer.trim().is_empty() {
        label_issuer
    } else {
        issuer.trim().to_string()
    };
    Ok(Some(ParsedOtpAuth {
        issuer: final_issuer,
        account,
        secret,
        algorithm,
        digits,
        period: 30,
    }))
}

/// Parse a Google Authenticator `otpauth-migration://offline?data=...` batch export URI.
/// HOTP entries inside the batch are skipped; returns all valid TOTP entries.
pub fn parse_otpauth_migration_uri(uri: &str) -> BlinkResult<Vec<ParsedOtpAuth>> {
    let trimmed = uri.trim();
    if !trimmed.to_ascii_lowercase().starts_with("otpauth-migration://") {
        return Err(BlinkError::InvalidArgument(
            "URI is not a Google Authenticator otpauth-migration URI".into(),
        ));
    }
    let (_, query_raw) = trimmed.split_once('?').ok_or_else(|| {
        BlinkError::InvalidArgument("malformed otpauth-migration URI: missing query".into())
    })?;
    let mut data_b64: Option<String> = None;
    for pair in query_raw.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k.eq_ignore_ascii_case("data") {
                let decoded = percent_decode_str(v).decode_utf8().map_err(|_| {
                    BlinkError::InvalidArgument("invalid UTF-8 in migration data parameter".into())
                })?;
                // Some scanners/URL encoders turn '+' into space in query values.
                data_b64 = Some(decoded.replace(' ', "+"));
                break;
            }
        }
    }
    let data_b64 = data_b64.ok_or_else(|| {
        BlinkError::InvalidArgument("otpauth-migration URI is missing data parameter".into())
    })?;
    let raw = decode_base64_flexible(&data_b64)?;

    let mut entries = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let tag = read_pb_varint(&raw, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        if field_num == 1 && wire_type == 2 {
            let len = read_pb_varint(&raw, &mut pos)? as usize;
            if pos + len > raw.len() {
                return Err(BlinkError::InvalidArgument(
                    "truncated otp_parameters message in migration payload".into(),
                ));
            }
            if let Some(parsed) = parse_otp_parameters_pb(&raw[pos..pos + len])? {
                entries.push(parsed);
            }
            pos += len;
        } else {
            skip_pb_field(&raw, &mut pos, wire_type)?;
        }
    }

    if entries.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "otpauth-migration payload contained no TOTP accounts".into(),
        ));
    }
    Ok(entries)
}
