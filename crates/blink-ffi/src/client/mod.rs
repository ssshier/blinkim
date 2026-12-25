mod backup;
mod chat;
mod devices;
mod quick_drop;
mod totp;
mod updater;

pub use backup::{ffi_default_app_backup_filename, ffi_restore_app_backup_replace_identity};
pub(crate) use backup::map_restore_report;
pub(crate) use updater::map_update_status;

use crate::enums::{FfiAppLifecycleState, FfiBlinkError};
use crate::events::{
    AdapterBridge, FfiBlinkEventListener, FfiPlatformAdapters, ListenerBridge,
};
use crate::records::FfiBlinkConfig;
use blink_sdk::{BlinkClient, BlinkConfig};
use std::sync::Arc;

#[derive(uniffi::Object)]
pub struct FfiBlinkClient {
    pub(super) inner: Arc<BlinkClient>,
}

#[uniffi::export]
impl FfiBlinkClient {
    #[uniffi::constructor]
    pub fn start(
        config: FfiBlinkConfig,
        adapters: Box<dyn FfiPlatformAdapters>,
    ) -> Result<Arc<Self>, FfiBlinkError> {
        let cfg = BlinkConfig {
            data_dir: config.data_dir,
            device_name: config.device_name,
            listen_port: config.listen_port,
            auto_download_limit: config.auto_download_limit,
            enable_lan_discovery: true,
        };
        let inner = BlinkClient::start(cfg, Arc::new(AdapterBridge(adapters)))?;
        Ok(Arc::new(Self { inner }))
    }

    pub fn shutdown(&self) {
        self.inner.shutdown();
    }

    pub fn on_app_lifecycle(&self, state: FfiAppLifecycleState) {
        self.inner.on_app_lifecycle(state.into());
    }

    pub fn on_network_changed(&self) {
        self.inner.on_network_changed();
    }

    pub fn self_device_id(&self) -> Vec<u8> {
        self.inner.self_device_id().as_bytes().to_vec()
    }

    pub fn self_fingerprint(&self) -> String {
        self.inner.self_fingerprint()
    }

    pub fn device_name(&self) -> String {
        self.inner.device_name()
    }

    pub fn set_device_name(&self, name: Option<String>) -> Result<String, FfiBlinkError> {
        Ok(self.inner.set_device_name(name)?)
    }

    pub fn local_port(&self) -> u16 {
        self.inner.local_addr().port()
    }

    pub fn set_auto_clipboard_sync(&self, enabled: bool) {
        self.inner.set_auto_clipboard_sync(enabled);
    }

    pub fn auto_clipboard_sync(&self) -> bool {
        self.inner.auto_clipboard_sync()
    }

    pub fn subscribe_events(&self, listener: Box<dyn FfiBlinkEventListener>) {
        self.inner.subscribe_events(Box::new(ListenerBridge(
            listener,
            Arc::downgrade(&self.inner),
        )));
    }
}
