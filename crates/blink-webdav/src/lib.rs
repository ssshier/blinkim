//! `blink-webdav`: Lightweight, LAN-first WebDAV server for BlinkIM desktop.
//!
//! Defaults to strict read-only access with mandatory HTTP Basic Auth and
//! supports hot-toggling read-write mode at runtime without restarting.

mod auth;
mod handler;
mod http;
mod sandbox;
mod xml;

use rand::Rng;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use thiserror::Error;
use tokio::net::TcpListener;
use tokio::sync::watch;

#[derive(Debug, Error)]
pub enum WebDavError {
    #[error("invalid WebDAV configuration: {0}")]
    InvalidConfig(String),
    #[error("failed to bind WebDAV listener: {0}")]
    BindFailed(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFolder {
    pub alias: String,
    pub root_path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct WebDavConfig {
    pub bind_addr: SocketAddr,
    pub username: String,
    pub password: String,
    pub allow_write: bool,
    pub shares: Vec<SharedFolder>,
}

pub(crate) struct SharedRuntime {
    pub allow_write: AtomicBool,
    pub state: RwLock<MutableState>,
}

pub(crate) struct MutableState {
    pub username: String,
    pub password: String,
    pub shares: Vec<SharedFolder>,
}

pub struct WebDavServer {
    bound_addr: SocketAddr,
    runtime_state: Arc<SharedRuntime>,
    shutdown_tx: watch::Sender<bool>,
    owned_runtime: Option<tokio::runtime::Runtime>,
}

impl WebDavServer {
    /// Starts the WebDAV server on the current Tokio runtime.
    pub async fn start(config: WebDavConfig) -> Result<Self, WebDavError> {
        if config.username.trim().is_empty() || config.password.trim().is_empty() {
            return Err(WebDavError::InvalidConfig(
                "username and password must not be empty".into(),
            ));
        }

        let listener = TcpListener::bind(config.bind_addr)
            .await
            .map_err(|e| WebDavError::BindFailed(e.to_string()))?;
        let bound_addr = listener.local_addr()?;

        let runtime_state = Arc::new(SharedRuntime {
            allow_write: AtomicBool::new(config.allow_write),
            state: RwLock::new(MutableState {
                username: config.username,
                password: config.password,
                shares: normalize_shares(config.shares),
            }),
        });

        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        let loop_state = runtime_state.clone();
        tokio::spawn(async move {
            tracing::info!(%bound_addr, "blink-webdav listening");
            loop {
                tokio::select! {
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, _peer)) => {
                                let st = loop_state.clone();
                                tokio::spawn(handler::serve_connection(stream, st));
                            }
                            Err(err) => {
                                tracing::warn!(error = %err, "blink-webdav accept error");
                                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                            }
                        }
                    }
                }
            }
            tracing::info!(%bound_addr, "blink-webdav stopped");
        });

        Ok(Self {
            bound_addr,
            runtime_state,
            shutdown_tx,
            owned_runtime: None,
        })
    }

    /// Starts the WebDAV server on a dedicated background Tokio runtime (for GUI callers).
    pub fn start_standalone(config: WebDavConfig) -> Result<Self, WebDavError> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("blink-webdav")
            .enable_all()
            .build()?;
        let mut server = rt.block_on(Self::start(config))?;
        server.owned_runtime = Some(rt);
        Ok(server)
    }

    pub fn bound_addr(&self) -> SocketAddr {
        self.bound_addr
    }

    pub fn allow_write(&self) -> bool {
        self.runtime_state.allow_write.load(Ordering::Relaxed)
    }

    /// Hot-toggles read-only vs read-write mode without restarting the listener.
    pub fn set_allow_write(&self, allow_write: bool) {
        self.runtime_state
            .allow_write
            .store(allow_write, Ordering::Relaxed);
    }

    /// Hot-updates Basic Auth credentials without restarting the listener.
    pub fn update_credentials(
        &self,
        username: String,
        password: String,
    ) -> Result<(), WebDavError> {
        if username.trim().is_empty() || password.trim().is_empty() {
            return Err(WebDavError::InvalidConfig(
                "username and password must not be empty".into(),
            ));
        }
        if let Ok(mut guard) = self.runtime_state.state.write() {
            guard.username = username;
            guard.password = password;
        }
        Ok(())
    }

    /// Hot-updates the shared folders list without restarting the listener.
    pub fn update_shares(&self, shares: Vec<SharedFolder>) {
        if let Ok(mut guard) = self.runtime_state.state.write() {
            guard.shares = normalize_shares(shares);
        }
    }

    pub fn stop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        if let Some(rt) = self.owned_runtime.take() {
            rt.shutdown_timeout(std::time::Duration::from_millis(250));
        }
    }
}

impl Drop for WebDavServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn normalize_shares(raw: Vec<SharedFolder>) -> Vec<SharedFolder> {
    let mut out = Vec::with_capacity(raw.len());
    for mut folder in raw {
        let base = sanitize_alias(&folder.alias);
        let mut unique = base.clone();
        let mut idx = 2usize;
        while out.iter().any(|s: &SharedFolder| s.alias == unique) {
            unique = format!("{base}-{idx}");
            idx += 1;
        }
        folder.alias = unique;
        out.push(folder);
    }
    out
}

/// Generates a strong random password avoiding visually ambiguous characters.
pub fn generate_password(len: usize) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut rng = rand::thread_rng();
    let count = len.max(8);
    (0..count)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

/// Normalizes a folder display alias into a safe single URL path segment.
pub fn sanitize_alias(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|&c| c != '/' && c != '\\' && c != '\0' && !c.is_control())
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "Shared".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests;
