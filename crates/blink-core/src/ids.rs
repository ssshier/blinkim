use crate::error::{BlinkError, BlinkResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// 32-byte global unique device identifier: `BLAKE3(ed25519_public_key)`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub [u8; 32]);

impl DeviceId {
    pub fn from_ed25519_pub(pub_key: &[u8; 32]) -> Self {
        Self(*blake3::hash(pub_key).as_bytes())
    }

    pub fn from_slice(bytes: &[u8]) -> BlinkResult<Self> {
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| BlinkError::InvalidArgument("DeviceId must be 32 bytes".into()))?;
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn from_hex(s: &str) -> BlinkResult<Self> {
        let bytes = hex::decode(s.trim())
            .map_err(|_| BlinkError::InvalidArgument("invalid DeviceId hex".into()))?;
        Self::from_slice(&bytes)
    }

    /// 8-character human-readable short fingerprint, e.g. `A7F3-92C1`.
    pub fn short_fingerprint(&self) -> String {
        let h = hex::encode_upper(&self.0[..4]);
        format!("{}-{}", &h[0..4], &h[4..8])
    }
}

impl fmt::Debug for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceId({})", self.short_fingerprint())
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.short_fingerprint())
    }
}

/// 32-byte conversation identifier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConversationId(pub [u8; 32]);

impl ConversationId {
    /// Deterministic 1v1 Chat ID: `blake3("chat" || sort(device_a, device_b))`.
    pub fn direct_chat(a: DeviceId, b: DeviceId) -> Self {
        let (first, second) = if a.0 <= b.0 { (a.0, b.0) } else { (b.0, a.0) };
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"chat");
        hasher.update(&first);
        hasher.update(&second);
        Self(*hasher.finalize().as_bytes())
    }

    /// Group conversation ID derived from a fresh UUIDv7.
    pub fn new_group() -> Self {
        let uuid = Uuid::now_v7();
        let mut bytes = [0u8; 32];
        bytes[..16].copy_from_slice(uuid.as_bytes());
        bytes[16..].copy_from_slice(&blake3::hash(uuid.as_bytes()).as_bytes()[..16]);
        Self(bytes)
    }

    /// Shared Self-Cluster conversation ID derived from cluster secret/seed.
    pub fn self_cluster(seed: &[u8]) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"self_cluster");
        hasher.update(seed);
        Self(*hasher.finalize().as_bytes())
    }

    pub fn from_slice(bytes: &[u8]) -> BlinkResult<Self> {
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| BlinkError::InvalidArgument("ConversationId must be 32 bytes".into()))?;
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
}

impl fmt::Debug for ConversationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ConvId({})", &self.to_hex()[..8])
    }
}

/// 16-byte UUIDv7 message identifier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MessageId(pub [u8; 16]);

impl MessageId {
    pub fn new() -> Self {
        Self(*Uuid::now_v7().as_bytes())
    }

    pub fn from_slice(bytes: &[u8]) -> BlinkResult<Self> {
        let arr: [u8; 16] = bytes
            .try_into()
            .map_err(|_| BlinkError::InvalidArgument("MessageId must be 16 bytes".into()))?;
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
}

impl Default for MessageId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for MessageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MsgId({})", &self.to_hex()[..8])
    }
}

/// 64-bit Hybrid Logical Clock timestamp:
/// upper 48 bits = physical milliseconds since Unix epoch,
/// lower 16 bits = monotonic logical counter.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct HlcTimestamp(pub u64);

impl HlcTimestamp {
    pub const COUNTER_MASK: u64 = 0xFFFF;
    pub const MAX_WALL_MS: u64 = (1u64 << 48) - 1;

    pub fn new(wall_ms: u64, counter: u16) -> Self {
        let clamped_ms = wall_ms & Self::MAX_WALL_MS;
        Self((clamped_ms << 16) | (counter as u64))
    }

    pub fn wall_ms(self) -> u64 {
        self.0 >> 16
    }

    pub fn counter(self) -> u16 {
        (self.0 & Self::COUNTER_MASK) as u16
    }

    pub fn as_u64(self) -> u64 {
        self.0
    }
}

/// Thread-safe Hybrid Logical Clock generator.
#[derive(Debug)]
pub struct HlcClock {
    last: Mutex<HlcTimestamp>,
}

impl HlcClock {
    pub fn new() -> Self {
        Self {
            last: Mutex::new(HlcTimestamp::new(current_wall_ms(), 0)),
        }
    }

    pub fn with_initial(initial: HlcTimestamp) -> Self {
        Self {
            last: Mutex::new(initial),
        }
    }

    pub fn now(&self) -> HlcTimestamp {
        self.now_with_wall(current_wall_ms())
    }

    pub fn now_with_wall(&self, physical_ms: u64) -> HlcTimestamp {
        let mut last = self.last.lock();
        let last_ms = last.wall_ms();
        let next = if physical_ms > last_ms {
            HlcTimestamp::new(physical_ms, 0)
        } else if last.counter() < u16::MAX {
            HlcTimestamp::new(last_ms, last.counter() + 1)
        } else {
            HlcTimestamp::new(last_ms + 1, 0)
        };
        *last = next;
        next
    }

    pub fn receive(&self, remote: HlcTimestamp) -> HlcTimestamp {
        self.receive_with_wall(remote, current_wall_ms())
    }

    /// Maximum forward skew accepted from a remote HLC timestamp (1 hour).
    pub const MAX_DRIFT_MS: u64 = 3_600_000;
    /// Highest 48-bit wall_ms whose encoded 64-bit HLC remains non-negative as SQLite `i64`.
    const MAX_SIGNED_WALL_MS: u64 = (i64::MAX as u64) >> 16;

    pub fn receive_with_wall(&self, remote: HlcTimestamp, physical_ms: u64) -> HlcTimestamp {
        let mut last = self.last.lock();
        let safe_physical = physical_ms.min(Self::MAX_SIGNED_WALL_MS);
        let last_ms = last.wall_ms();
        let remote_ms = remote.wall_ms();
        let max_allowed_remote = safe_physical
            .saturating_add(Self::MAX_DRIFT_MS)
            .min(Self::MAX_SIGNED_WALL_MS);
        let clamped_remote_ms = remote_ms.min(max_allowed_remote);
        let remote_unclamped = clamped_remote_ms == remote_ms;
        let max_ms = safe_physical.max(last_ms).max(clamped_remote_ms);

        let next = if max_ms == last_ms && max_ms == clamped_remote_ms {
            let remote_c = if remote_unclamped { remote.counter() } else { 0 };
            let next_c = last.counter().max(remote_c).saturating_add(1);
            HlcTimestamp::new(max_ms, next_c)
        } else if max_ms == last_ms {
            HlcTimestamp::new(max_ms, last.counter().saturating_add(1))
        } else if max_ms == clamped_remote_ms {
            let next_c = if remote_unclamped {
                remote.counter().saturating_add(1)
            } else {
                0
            };
            HlcTimestamp::new(max_ms, next_c)
        } else {
            HlcTimestamp::new(max_ms, 0)
        };
        *last = next;
        next
    }

    pub fn latest(&self) -> HlcTimestamp {
        *self.last.lock()
    }
}

impl Default for HlcClock {
    fn default() -> Self {
        Self::new()
    }
}

pub fn current_wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_chat_id_is_symmetric() {
        let a = DeviceId::from_ed25519_pub(&[1u8; 32]);
        let b = DeviceId::from_ed25519_pub(&[2u8; 32]);
        assert_eq!(
            ConversationId::direct_chat(a, b),
            ConversationId::direct_chat(b, a)
        );
        assert_eq!(a.short_fingerprint().len(), 9);
        assert_eq!(&a.short_fingerprint()[4..5], "-");
    }

    #[test]
    fn hlc_preserves_monotonicity_and_causality() {
        let clock = HlcClock::with_initial(HlcTimestamp::new(1_000, 0));
        let t1 = clock.now_with_wall(1_000);
        let t2 = clock.now_with_wall(1_000);
        assert!(t2 > t1);
        assert_eq!(t2.wall_ms(), 1_000);
        assert_eq!(t2.counter(), t1.counter() + 1);

        let remote = HlcTimestamp::new(1_500, 7);
        let merged = clock.receive_with_wall(remote, 1_000);
        assert!(merged > remote);
        assert_eq!(merged.wall_ms(), 1_500);
        assert_eq!(merged.counter(), 8);
    }

    #[test]
    fn hlc_clamps_future_drift_and_signed_limit() {
        let wall = 10_000_000u64;
        let clock = HlcClock::with_initial(HlcTimestamp::new(wall, 0));
        let far_future = HlcTimestamp::new(wall + HlcClock::MAX_DRIFT_MS + 999_999, 42);
        let merged = clock.receive_with_wall(far_future, wall);
        assert_eq!(merged.wall_ms(), wall + HlcClock::MAX_DRIFT_MS);
        assert_eq!(merged.counter(), 0);
        assert!(merged.as_u64() <= i64::MAX as u64);

        let high_bit = HlcTimestamp::new((1u64 << 48) - 1, u16::MAX);
        let merged_cap = clock.receive_with_wall(high_bit, (1u64 << 48) - 1);
        assert_eq!(merged_cap.wall_ms(), HlcClock::MAX_SIGNED_WALL_MS);
        assert!(merged_cap.as_u64() <= i64::MAX as u64);
    }

}
