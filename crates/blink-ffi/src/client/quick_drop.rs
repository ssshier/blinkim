use super::FfiBlinkClient;
use crate::enums::{FfiBlinkError, FfiQuickDropReceivePolicy};
use crate::mappers::{map_quick_drop_session, parse_id_16};
use crate::records::FfiQuickDropSessionView;
use blink_core::DeviceId;
use std::path::PathBuf;

#[uniffi::export]
impl FfiBlinkClient {
    pub fn send_quick_drop(
        &self,
        target_device_id: Vec<u8>,
        paths: Vec<String>,
    ) -> Result<FfiQuickDropSessionView, FfiBlinkError> {
        let peer = DeviceId::from_slice(&target_device_id)?;
        let session = self.inner.send_quick_drop(peer, paths)?;
        Ok(map_quick_drop_session(&session))
    }

    pub fn respond_quick_drop(
        &self,
        session_id: Vec<u8>,
        accept: bool,
        save_dir: Option<String>,
    ) -> Result<FfiQuickDropSessionView, FfiBlinkError> {
        let sid = parse_id_16(&session_id, "Quick Drop session id")?;
        let session = self
            .inner
            .respond_quick_drop(sid, accept, save_dir.map(PathBuf::from))?;
        Ok(map_quick_drop_session(&session))
    }

    pub fn cancel_quick_drop(&self, session_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        let sid = parse_id_16(&session_id, "Quick Drop session id")?;
        Ok(self.inner.cancel_quick_drop(sid)?)
    }

    pub fn list_quick_drop_sessions(&self) -> Vec<FfiQuickDropSessionView> {
        self.inner
            .list_quick_drop_sessions()
            .iter()
            .map(map_quick_drop_session)
            .collect()
    }

    pub fn clear_quick_drop_history(&self) {
        self.inner.clear_quick_drop_history();
    }

    pub fn quick_drop_receive_policy(&self) -> FfiQuickDropReceivePolicy {
        self.inner.quick_drop_receive_policy().into()
    }

    pub fn set_quick_drop_receive_policy(&self, policy: FfiQuickDropReceivePolicy) {
        self.inner.set_quick_drop_receive_policy(policy.into());
    }

    pub fn default_quick_drop_dir(&self) -> String {
        self.inner
            .default_quick_drop_dir()
            .to_string_lossy()
            .into_owned()
    }

    pub fn set_quick_drop_save_dir(&self, dir: Option<String>) {
        self.inner.set_quick_drop_save_dir(dir.map(PathBuf::from));
    }
}
