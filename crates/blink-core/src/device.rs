use crate::error::{BlinkError, BlinkResult};
use crate::ids::{DeviceId, HlcTimestamp};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TrustLevel {
    Unverified = 0,
    Verified = 1,
    SelfCluster = 2,
}

impl TrustLevel {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Verified,
            2 => Self::SelfCluster,
            _ => Self::Unverified,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlatformOs {
    Windows,
    MacOs,
    Linux,
    Ios,
    Android,
    Unknown,
}

impl PlatformOs {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Unknown
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Windows => "win",
            Self::MacOs => "mac",
            Self::Linux => "linux",
            Self::Ios => "ios",
            Self::Android => "android",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse_str(s: &str) -> Self {
        match s {
            "win" | "windows" => Self::Windows,
            "mac" | "macos" => Self::MacOs,
            "linux" => Self::Linux,
            "ios" => Self::Ios,
            "android" => Self::Android,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: DeviceId,
    pub nickname: String,
    pub ed25519_pub: [u8; 32],
    pub x25519_pub: [u8; 32],
    pub trust_level: TrustLevel,
    pub is_self: bool,
    pub os: PlatformOs,
    pub last_ip: Option<String>,
    pub port: u16,
    pub last_seen_at: u64,
    pub online: bool,
}


/// Payload encoded inside a `blinkim://pair?v=1&...` one-tap QR pairing / direct-connect URI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingQrPayload {
    pub device_id: DeviceId,
    pub addr: String,
    pub pin: String,
    pub allow_self: bool,
    pub device_name: String,
}

fn percent_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode_component(input: &str) -> BlinkResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                if i + 2 >= bytes.len() {
                    return Err(BlinkError::InvalidArgument(
                        "truncated percent-encoding in URI".into(),
                    ));
                }
                let hi = (bytes[i + 1] as char)
                    .to_digit(16)
                    .ok_or_else(|| BlinkError::InvalidArgument("invalid percent-encoding".into()))?;
                let lo = (bytes[i + 2] as char)
                    .to_digit(16)
                    .ok_or_else(|| BlinkError::InvalidArgument("invalid percent-encoding".into()))?;
                out.push(((hi << 4) | lo) as u8);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out)
        .map_err(|_| BlinkError::InvalidArgument("non-UTF8 percent-encoded URI component".into()))
}

impl PairingQrPayload {
    /// Encode as `blinkim://pair?v=1&id=<hex>&addr=<ip:port>&pin=<6-digit>&self=<0|1>&name=<encoded>`.
    pub fn to_uri(&self) -> BlinkResult<String> {
        let parsed_addr: std::net::SocketAddr = self
            .addr
            .trim()
            .parse()
            .map_err(|_| BlinkError::InvalidArgument(format!("invalid pairing addr: {}", self.addr)))?;
        if parsed_addr.port() == 0 {
            return Err(BlinkError::InvalidArgument(
                "pairing addr port must be non-zero".into(),
            ));
        }
        let pin = self.pin.trim();
        if pin.len() != 6 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BlinkError::InvalidArgument(
                "pairing PIN must be exactly 6 digits".into(),
            ));
        }
        let mut uri = format!(
            "blinkim://pair?v=1&id={}&addr={}&pin={}&self={}",
            self.device_id.to_hex(),
            percent_encode_component(&parsed_addr.to_string()),
            pin,
            if self.allow_self { "1" } else { "0" }
        );
        let name = self.device_name.trim();
        if !name.is_empty() {
            uri.push_str("&name=");
            uri.push_str(&percent_encode_component(name));
        }
        Ok(uri)
    }

    /// Parse and validate a `blinkim://pair?v=1&...` URI.
    pub fn parse_uri(uri: &str) -> BlinkResult<Self> {
        let trimmed = uri.trim();
        let query = trimmed
            .strip_prefix("blinkim://pair?")
            .ok_or_else(|| BlinkError::InvalidArgument("URI must start with blinkim://pair?".into()))?;
        let mut version: Option<String> = None;
        let mut id_hex: Option<String> = None;
        let mut addr_str: Option<String> = None;
        let mut pin_str: Option<String> = None;
        let mut allow_self = false;
        let mut device_name = String::new();

        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair
                .split_once('=')
                .ok_or_else(|| BlinkError::InvalidArgument("malformed query parameter".into()))?;
            let decoded = percent_decode_component(v)?;
            match k {
                "v" => version = Some(decoded),
                "id" => id_hex = Some(decoded),
                "addr" => addr_str = Some(decoded),
                "pin" => pin_str = Some(decoded),
                "self" => {
                    allow_self = matches!(decoded.as_str(), "1" | "true" | "TRUE" | "yes");
                }
                "name" => device_name = decoded,
                _ => {}
            }
        }

        if version.as_deref() != Some("1") {
            return Err(BlinkError::InvalidArgument(format!(
                "unsupported pairing QR version: {}",
                version.unwrap_or_else(|| "<missing>".into())
            )));
        }
        let device_id = DeviceId::from_hex(
            id_hex
                .as_deref()
                .ok_or_else(|| BlinkError::InvalidArgument("missing pairing device id".into()))?,
        )?;
        let addr_raw = addr_str
            .ok_or_else(|| BlinkError::InvalidArgument("missing pairing addr".into()))?;
        let parsed_addr: std::net::SocketAddr = addr_raw
            .trim()
            .parse()
            .map_err(|_| BlinkError::InvalidArgument(format!("invalid pairing addr: {addr_raw}")))?;
        if parsed_addr.port() == 0 {
            return Err(BlinkError::InvalidArgument(
                "pairing addr port must be non-zero".into(),
            ));
        }
        let pin = pin_str
            .ok_or_else(|| BlinkError::InvalidArgument("missing pairing pin".into()))?;
        if pin.len() != 6 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BlinkError::InvalidArgument(
                "pairing PIN must be exactly 6 digits".into(),
            ));
        }
        Ok(Self {
            device_id,
            addr: parsed_addr.to_string(),
            pin,
            allow_self,
            device_name,
        })
    }
}

/// Wire protocol frames multiplexed over QUIC Control stream.
/// Membership record exchanged between `SelfCluster` peers for automatic pairwise linking and
/// HLC-ordered revocation tombstones (prevents removed devices from resurrecting on reconnect).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfClusterRosterEntry {
    pub device_id: DeviceId,
    pub nickname: String,
    pub ed25519_pub: [u8; 32],
    pub x25519_pub: [u8; 32],
    pub os: PlatformOs,
    pub last_ip: Option<String>,
    pub port: u16,
    pub updated_hlc: HlcTimestamp,
    pub revoked: bool,
    pub actor_device_id: DeviceId,
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_qr_uri_roundtrip_and_validation() {
        let dev_id = DeviceId::from_ed25519_pub(&[0xAB; 32]);
        let payload = PairingQrPayload {
            device_id: dev_id,
            addr: "192.168.10.24:42420".into(),
            pin: "042819".into(),
            allow_self: true,
            device_name: "泽克的 MacBook Pro".into(),
        };
        let uri = payload.to_uri().unwrap();
        assert!(uri.starts_with("blinkim://pair?v=1&"));
        let parsed = PairingQrPayload::parse_uri(&uri).unwrap();
        assert_eq!(parsed, payload);

        // IPv6 address roundtrip
        let v6 = PairingQrPayload {
            device_id: dev_id,
            addr: "[::1]:54321".into(),
            pin: "999000".into(),
            allow_self: false,
            device_name: "Office Linux".into(),
        };
        let v6_uri = v6.to_uri().unwrap();
        assert_eq!(PairingQrPayload::parse_uri(&v6_uri).unwrap(), v6);

        // Reject invalid scheme, version, pin, port 0, and malformed id
        assert!(PairingQrPayload::parse_uri("https://example.com").is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace("v=1", "v=2")).is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace("pin=042819", "pin=1234")).is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace("42420", "0")).is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace(&dev_id.to_hex(), "deadbeef")).is_err());
    }
}
