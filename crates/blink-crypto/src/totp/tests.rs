use super::otpauth::URI_COMPONENT_ENCODE_SET;
use super::*;
use percent_encoding::utf8_percent_encode;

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

    let minimal =
        parse_otpauth_uri("otpauth://totp/alice@acme.test?secret=JBSWY3DPEHPK3PXP").unwrap();
    assert_eq!(minimal.issuer, "");
    assert_eq!(minimal.account, "alice@acme.test");
    assert_eq!(minimal.algorithm, TotpAlgorithm::Sha1);
    assert_eq!(minimal.digits, 6);
    assert_eq!(minimal.period, 30);

    let err_mig = parse_otpauth_uri("otpauth-migration://offline?data=abc").unwrap_err();
    assert!(err_mig.to_string().contains("otpauth-migration"));

    let err_hotp =
        parse_otpauth_uri("otpauth://hotp/Test:a?secret=JBSWY3DPEHPK3PXP&counter=1").unwrap_err();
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

fn encode_b64_standard(bytes: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 0x3f) as usize] as char);
        out.push(TBL[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TBL[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TBL[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn push_pb_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn push_pb_bytes(out: &mut Vec<u8>, field_num: u64, data: &[u8]) {
    push_pb_varint(out, (field_num << 3) | 2);
    push_pb_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

fn push_pb_uint(out: &mut Vec<u8>, field_num: u64, v: u64) {
    push_pb_varint(out, field_num << 3);
    push_pb_varint(out, v);
}

#[test]
fn google_authenticator_migration_uri_decodes_multiple_totp_and_skips_hotp() {
    let mut otp1 = Vec::new();
    push_pb_bytes(&mut otp1, 1, b"12345678901234567890");
    push_pb_bytes(&mut otp1, 2, b"GitHub:alice@acme.test");
    push_pb_bytes(&mut otp1, 3, b"GitHub");
    push_pb_uint(&mut otp1, 4, 2); // SHA256
    push_pb_uint(&mut otp1, 5, 2); // 8 digits
    push_pb_uint(&mut otp1, 6, 2); // TOTP

    let mut otp2_hotp = Vec::new();
    push_pb_bytes(&mut otp2_hotp, 1, b"HOTP_SECRET_BYTES");
    push_pb_bytes(&mut otp2_hotp, 2, b"LegacyHOTP");
    push_pb_uint(&mut otp2_hotp, 6, 1); // HOTP -> skipped

    let mut otp3 = Vec::new();
    push_pb_bytes(&mut otp3, 1, b"SECOND_SECRET_123456");
    push_pb_bytes(&mut otp3, 2, b"Cloudflare:ops@acme.test");
    push_pb_uint(&mut otp3, 4, 1); // SHA1
    push_pb_uint(&mut otp3, 5, 1); // 6 digits
    push_pb_uint(&mut otp3, 6, 2); // TOTP

    let mut payload = Vec::new();
    push_pb_bytes(&mut payload, 1, &otp1);
    push_pb_bytes(&mut payload, 1, &otp2_hotp);
    push_pb_bytes(&mut payload, 1, &otp3);
    push_pb_uint(&mut payload, 2, 1); // version = 1

    let b64 = encode_b64_standard(&payload);
    let encoded = utf8_percent_encode(&b64, URI_COMPONENT_ENCODE_SET).to_string();
    let uri = format!("otpauth-migration://offline?data={encoded}");

    let parsed = parse_otpauth_migration_uri(&uri).unwrap();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].issuer, "GitHub");
    assert_eq!(parsed[0].account, "alice@acme.test");
    assert_eq!(parsed[0].algorithm, TotpAlgorithm::Sha256);
    assert_eq!(parsed[0].digits, 8);
    assert_eq!(parsed[0].secret, b"12345678901234567890");

    assert_eq!(parsed[1].issuer, "Cloudflare");
    assert_eq!(parsed[1].account, "ops@acme.test");
    assert_eq!(parsed[1].algorithm, TotpAlgorithm::Sha1);
    assert_eq!(parsed[1].digits, 6);

    // Invalid URIs rejected cleanly.
    assert!(parse_otpauth_migration_uri("otpauth://totp/a?secret=JBSWY3DPEHPK3PXP").is_err());
    assert!(parse_otpauth_migration_uri("otpauth-migration://offline").is_err());
    assert!(parse_otpauth_migration_uri("otpauth-migration://offline?data=***").is_err());
}
