use crate::error::{BlinkError, BlinkResult};
use crate::ids::{DeviceId, HlcTimestamp};
use serde::{Deserialize, Serialize};

/// Hash algorithm supported by RFC 6238 TOTP entries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum TotpAlgorithm {
    #[default]
    Sha1 = 0,
    Sha256 = 1,
    Sha512 = 2,
}

impl TotpAlgorithm {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Sha256,
            2 => Self::Sha512,
            _ => Self::Sha1,
        }
    }

    pub fn parse_label(s: &str) -> BlinkResult<Self> {
        match s.trim().to_ascii_uppercase().replace('-', "").as_str() {
            "" | "SHA1" => Ok(Self::Sha1),
            "SHA256" => Ok(Self::Sha256),
            "SHA512" => Ok(Self::Sha512),
            other => Err(BlinkError::InvalidArgument(format!(
                "unsupported TOTP algorithm: {other}"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sha1 => "SHA1",
            Self::Sha256 => "SHA256",
            Self::Sha512 => "SHA512",
        }
    }
}

/// Encrypted payload portion of a TOTP vault entry.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpEntryPayload {
    pub issuer: String,
    pub account: String,
    pub secret: Vec<u8>,
    #[serde(default)]
    pub algorithm: TotpAlgorithm,
    #[serde(default = "default_totp_digits")]
    pub digits: u8,
    #[serde(default = "default_totp_period")]
    pub period: u32,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub created_at_ms: i64,
}

fn default_totp_digits() -> u8 {
    6
}

fn default_totp_period() -> u32 {
    30
}

impl std::fmt::Debug for TotpEntryPayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpEntryPayload")
            .field("issuer", &self.issuer)
            .field("account", &self.account)
            .field("secret", &"<redacted>")
            .field("algorithm", &self.algorithm)
            .field("digits", &self.digits)
            .field("period", &self.period)
            .field("pinned", &self.pinned)
            .field("sort_order", &self.sort_order)
            .finish()
    }
}

/// Full TOTP vault record with LWW CRDT version metadata and tombstone flag.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpEntry {
    pub id: [u8; 16],
    pub payload: TotpEntryPayload,
    pub updated_at: HlcTimestamp,
    pub updated_by: DeviceId,
    #[serde(default)]
    pub deleted: bool,
}

impl std::fmt::Debug for TotpEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpEntry")
            .field("id", &hex::encode(self.id))
            .field("payload", &self.payload)
            .field("updated_at", &self.updated_at)
            .field("updated_by", &self.updated_by)
            .field("deleted", &self.deleted)
            .finish()
    }
}

/// Secret-free projection of a TOTP entry rendered by desktop and mobile UIs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpCodeView {
    pub id: [u8; 16],
    pub issuer: String,
    pub account: String,
    pub note: String,
    pub algorithm: TotpAlgorithm,
    pub digits: u8,
    pub period: u32,
    pub pinned: bool,
    pub sort_order: i32,
    pub code: String,
    pub next_code: String,
    pub remaining_secs: u32,
}

/// Parsed `otpauth://totp/` preview returned prior to saving.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpParsedPreview {
    pub issuer: String,
    pub account: String,
    pub algorithm: TotpAlgorithm,
    pub digits: u8,
    pub period: u32,
    pub current_code: String,
    pub remaining_secs: u32,
    pub duplicate_entry_id: Option<[u8; 16]>,
    pub duplicate_label: Option<String>,
}

/// Compact version entry exchanged during stateless `SelfCluster` TOTP vault sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpVersionDigest {
    pub entry_id: [u8; 16],
    pub updated_hlc: HlcTimestamp,
    pub updated_by: DeviceId,
}

/// Summary returned by batch TOTP / encrypted `.blinkbackup` import operations.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpImportReport {
    pub imported: u32,
    pub skipped_duplicates: u32,
    pub skipped_invalid: u32,
    pub has_identity: bool,
}

