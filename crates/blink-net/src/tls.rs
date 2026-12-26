//! Self-signed QUIC TLS configuration using `ring`.

use blink_core::{BlinkError, BlinkResult, DeviceId};
use quinn::{ClientConfig, ServerConfig};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::sync::Arc;

pub(crate) fn build_quic_configs(device_id: &DeviceId) -> BlinkResult<(ServerConfig, ClientConfig)> {
    let cert = rcgen::generate_simple_self_signed(vec![
        "blinkim.local".to_string(),
        device_id.short_fingerprint(),
    ])
    .map_err(|e| BlinkError::Network(format!("rcgen cert failed: {e}")))?;

    let cert_der = CertificateDer::from(cert.cert);
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der()));

    let mut transport = quinn::TransportConfig::default();
    transport.keep_alive_interval(Some(std::time::Duration::from_secs(5)));
    if let Ok(idle) = quinn::IdleTimeout::try_from(std::time::Duration::from_secs(20)) {
        transport.max_idle_timeout(Some(idle));
    }
    transport.max_concurrent_uni_streams(256u32.into());
    transport.stream_receive_window((8 * 1024 * 1024u32).into());
    transport.receive_window((64 * 1024 * 1024u32).into());
    transport.send_window(64 * 1024 * 1024);
    let transport = Arc::new(transport);

    let provider = Arc::new(ring_crypto_provider());

    let mut server_crypto = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| BlinkError::Network(format!("rustls server versions failed: {e}")))?
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .map_err(|e| BlinkError::Network(format!("rustls server cert failed: {e}")))?;
    server_crypto.max_early_data_size = u32::MAX;
    server_crypto
        .quic_initial_suite()
        .map_err(|e| BlinkError::Network(format!("rustls server quic_initial_suite failed: {e}")))?;
    let quic_server_crypto = quinn::crypto::rustls::QuicServerConfig::try_from(server_crypto)
        .map_err(|e| BlinkError::Network(format!("quic server crypto failed: {e}")))?;
    let mut server_cfg = ServerConfig::with_crypto(Arc::new(quic_server_crypto));
    server_cfg.transport_config(transport.clone());

    // Device identity authenticity is enforced at the E2EE Ed25519/Noise layer (TOFU + SPAKE2).
    let client_crypto = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| BlinkError::Network(format!("rustls client versions failed: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SkipServerVerification))
        .with_no_client_auth();
    let quic_client_crypto = quinn::crypto::rustls::QuicClientConfig::try_from(client_crypto)
        .map_err(|e| BlinkError::Network(format!("quic client crypto failed: {e}")))?;
    let mut client_cfg = ClientConfig::new(Arc::new(quic_client_crypto));
    client_cfg.transport_config(transport);
    Ok((server_cfg, client_cfg))
}

// `ring` is intentionally pinned for portable Android NDK / cross-platform builds
// without requiring CMake/NASM for `aws-lc-rs`.
#[allow(deprecated)]
pub(crate) fn ring_crypto_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

#[derive(Debug)]
struct SkipServerVerification;

impl rustls::client::danger::ServerCertVerifier for SkipServerVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![
            rustls::SignatureScheme::RSA_PKCS1_SHA256,
            rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            rustls::SignatureScheme::ED25519,
        ]
    }
}
