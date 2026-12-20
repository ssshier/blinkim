use thiserror::Error;

#[derive(Debug, Error)]
pub enum BlinkError {
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("pairing error: {0}")]
    Pairing(String),
    #[error("clipboard error: {0}")]
    Clipboard(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("internal error: {0}")]
    Internal(String),
}

pub type BlinkResult<T> = Result<T, BlinkError>;

