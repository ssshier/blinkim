//! Desktop WebDAV server controller integrated into `BlinkApp`.

use super::BlinkApp;
use crate::desktop_prefs::{WebDavPrefs, WebDavSharePref};
use blink_webdav::{generate_password, sanitize_alias, SharedFolder, WebDavConfig, WebDavServer};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

pub(crate) const DEFAULT_WEBDAV_PORT: u16 = 18080;

pub(crate) struct WebDavState {
    pub enabled: bool,
    pub port: u16,
    pub port_input: String,
    pub username: String,
    pub password: String,
    pub show_password: bool,
    pub allow_write: bool,
    pub shares: Vec<SharedFolder>,
    pub server: Option<WebDavServer>,
    pub last_error: Option<String>,
}

impl WebDavState {
    pub(crate) fn from_prefs(prefs: &WebDavPrefs) -> Self {
        let port = if prefs.port == 0 {
            DEFAULT_WEBDAV_PORT
        } else {
            prefs.port
        };
        let username = if prefs.username.trim().is_empty() {
            "blink".to_string()
        } else {
            prefs.username.trim().to_string()
        };
        let password = if prefs.password.trim().is_empty() {
            generate_password(12)
        } else {
            prefs.password.clone()
        };
        let shares = prefs
            .shares
            .iter()
            .filter(|s| !s.path.trim().is_empty())
            .map(|s| SharedFolder {
                alias: sanitize_alias(&s.alias),
                root_path: PathBuf::from(&s.path),
            })
            .collect();
        Self {
            enabled: prefs.enabled,
            port,
            port_input: port.to_string(),
            username,
            password,
            show_password: false,
            allow_write: prefs.allow_write,
            shares,
            server: None,
            last_error: None,
        }
    }

    pub(crate) fn to_prefs(&self) -> WebDavPrefs {
        WebDavPrefs {
            enabled: self.enabled,
            port: self.port,
            username: self.username.clone(),
            password: self.password.clone(),
            allow_write: self.allow_write,
            shares: self
                .shares
                .iter()
                .map(|s| WebDavSharePref {
                    alias: s.alias.clone(),
                    path: s.root_path.to_string_lossy().into_owned(),
                })
                .collect(),
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.server.is_some()
    }
}

impl BlinkApp {
    pub(crate) fn webdav_lan_url(&self) -> String {
        let ip = self.client.preferred_lan_ip();
        let port = self
            .webdav
            .server
            .as_ref()
            .map(|s| s.bound_addr().port())
            .unwrap_or(self.webdav.port);
        format!("http://{ip}:{port}/")
    }

    pub(crate) fn start_webdav(&mut self) {
        if self.webdav.server.is_some() {
            return;
        }
        if self.webdav.username.trim().is_empty() || self.webdav.password.trim().is_empty() {
            self.webdav.last_error = Some(self.i18n.t("webdav-err-empty-auth"));
            self.webdav.enabled = false;
            return;
        }
        let cfg = WebDavConfig {
            bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), self.webdav.port),
            username: self.webdav.username.trim().to_string(),
            password: self.webdav.password.clone(),
            allow_write: self.webdav.allow_write,
            shares: self.webdav.shares.clone(),
        };
        match WebDavServer::start_standalone(cfg) {
            Ok(server) => {
                self.webdav.server = Some(server);
                self.webdav.enabled = true;
                self.webdav.last_error = None;
                self.save_prefs();
                self.toast_msg = Some(self.i18n.t("webdav-toast-started"));
            }
            Err(err) => {
                self.webdav.enabled = false;
                self.webdav.last_error = Some(err.to_string());
                self.save_prefs();
                self.toast_msg = Some(err.to_string());
            }
        }
    }

    pub(crate) fn stop_webdav(&mut self) {
        if let Some(mut srv) = self.webdav.server.take() {
            srv.stop();
        }
        self.webdav.enabled = false;
        self.webdav.last_error = None;
        self.save_prefs();
        self.toast_msg = Some(self.i18n.t("webdav-toast-stopped"));
    }

    pub(crate) fn set_webdav_allow_write(&mut self, allow_write: bool) {
        self.webdav.allow_write = allow_write;
        if let Some(ref srv) = self.webdav.server {
            srv.set_allow_write(allow_write);
        }
        self.save_prefs();
        self.toast_msg = Some(if allow_write {
            self.i18n.t("webdav-toast-rw-on")
        } else {
            self.i18n.t("webdav-toast-ro-on")
        });
    }

    pub(crate) fn apply_webdav_credentials(&mut self) {
        let user = self.webdav.username.trim().to_string();
        let pass = self.webdav.password.trim().to_string();
        if user.is_empty() || pass.is_empty() {
            self.toast_msg = Some(self.i18n.t("webdav-err-empty-auth"));
            return;
        }
        self.webdav.username = user.clone();
        self.webdav.password = pass.clone();
        if let Some(ref srv) = self.webdav.server {
            if let Err(err) = srv.update_credentials(user, pass) {
                self.toast_msg = Some(err.to_string());
                return;
            }
        }
        self.save_prefs();
        self.toast_msg = Some(self.i18n.t("webdav-toast-auth-saved"));
    }

    pub(crate) fn regenerate_webdav_password(&mut self) {
        self.webdav.password = generate_password(12);
        self.apply_webdav_credentials();
    }

    pub(crate) fn apply_webdav_port(&mut self) {
        let Ok(parsed) = self.webdav.port_input.trim().parse::<u16>() else {
            self.toast_msg = Some(self.i18n.t("webdav-err-invalid-port"));
            self.webdav.port_input = self.webdav.port.to_string();
            return;
        };
        if parsed < 1024 {
            self.toast_msg = Some(self.i18n.t("webdav-err-invalid-port"));
            self.webdav.port_input = self.webdav.port.to_string();
            return;
        }
        if parsed == self.webdav.port {
            return;
        }
        self.webdav.port = parsed;
        let was_running = self.webdav.server.is_some();
        if was_running {
            if let Some(mut srv) = self.webdav.server.take() {
                srv.stop();
            }
            self.start_webdav();
        } else {
            self.save_prefs();
            self.toast_msg = Some(self.i18n.t("webdav-toast-port-saved"));
        }
    }

    pub(crate) fn add_webdav_share(&mut self, path: PathBuf) {
        if !path.is_dir() {
            return;
        }
        if self.webdav.shares.iter().any(|s| s.root_path == path) {
            self.toast_msg = Some(self.i18n.t("webdav-toast-share-exists"));
            return;
        }
        let base_alias = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(sanitize_alias)
            .unwrap_or_else(|| "Shared".to_string());
        let mut alias = base_alias.clone();
        let mut idx = 2usize;
        while self.webdav.shares.iter().any(|s| s.alias == alias) {
            alias = format!("{base_alias}-{idx}");
            idx += 1;
        }
        self.webdav.shares.push(SharedFolder {
            alias,
            root_path: path,
        });
        if let Some(ref srv) = self.webdav.server {
            srv.update_shares(self.webdav.shares.clone());
        }
        self.save_prefs();
        self.toast_msg = Some(self.i18n.t("webdav-toast-share-added"));
    }

    pub(crate) fn remove_webdav_share(&mut self, idx: usize) {
        if idx < self.webdav.shares.len() {
            self.webdav.shares.remove(idx);
            if let Some(ref srv) = self.webdav.server {
                srv.update_shares(self.webdav.shares.clone());
            }
            self.save_prefs();
            self.toast_msg = Some(self.i18n.t("webdav-toast-share-removed"));
        }
    }

    pub(crate) fn send_webdav_to_self_cluster(&mut self) {
        let url = self.webdav_lan_url();
        let mode_label = if self.webdav.allow_write {
            self.i18n.t("webdav-mode-rw")
        } else {
            self.i18n.t("webdav-mode-ro")
        };
        let msg = format!(
            "BlinkIM WebDAV ({mode_label})\nURL: {url}\nUser: {}\nPass: {}",
            self.webdav.username, self.webdav.password
        );
        let self_conv = self.client.self_conversation_id();
        match self.client.send_text(self_conv, msg, None, vec![]) {
            Ok(_) => {
                self.toast_msg = Some(self.i18n.t("webdav-toast-sent-self"));
                self.refresh();
            }
            Err(err) => {
                self.toast_msg = Some(err.to_string());
            }
        }
    }
}
