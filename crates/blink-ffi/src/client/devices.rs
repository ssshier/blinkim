use super::FfiBlinkClient;
use crate::enums::FfiBlinkError;
use crate::mappers::{map_conv, map_device};
use crate::records::{FfiConversationSummary, FfiDeviceInfo};
use blink_core::{ConversationId, DeviceId};

#[uniffi::export]
impl FfiBlinkClient {
    pub fn connect_manual_address(&self, ip_port: String) -> Result<(), FfiBlinkError> {
        self.inner.connect_manual_address(&ip_port)?;
        Ok(())
    }

    pub fn list_discovered_devices(&self) -> Vec<FfiDeviceInfo> {
        self.inner
            .list_discovered_devices()
            .iter()
            .map(|device| map_device(device, self.inner.self_device_id()))
            .collect()
    }

    pub fn start_pairing(&self, device_id: Vec<u8>) -> Result<String, FfiBlinkError> {
        Ok(self
            .inner
            .start_pairing(DeviceId::from_slice(&device_id)?)?)
    }

    pub fn cancel_pairing(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.cancel_pairing(DeviceId::from_slice(&device_id)?);
        Ok(())
    }

    pub fn confirm_pairing(
        &self,
        device_id: Vec<u8>,
        pin: String,
        mark_as_self: bool,
    ) -> Result<(), FfiBlinkError> {
        self.inner
            .confirm_pairing(DeviceId::from_slice(&device_id)?, &pin, mark_as_self)?;
        Ok(())
    }

    pub fn request_self_upgrade(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .request_self_upgrade(DeviceId::from_slice(&device_id)?)?;
        Ok(())
    }

    pub fn respond_self_upgrade(
        &self,
        device_id: Vec<u8>,
        accept: bool,
    ) -> Result<(), FfiBlinkError> {
        self.inner
            .respond_self_upgrade(DeviceId::from_slice(&device_id)?, accept)?;
        Ok(())
    }

    pub fn cancel_self_upgrade(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .cancel_self_upgrade(DeviceId::from_slice(&device_id)?);
        Ok(())
    }

    pub fn create_group(
        &self,
        title: String,
        member_ids: Vec<Vec<u8>>,
    ) -> Result<FfiConversationSummary, FfiBlinkError> {
        let mut members = Vec::with_capacity(member_ids.len());
        for m in member_ids {
            members.push(DeviceId::from_slice(&m)?);
        }
        let c = self.inner.create_group(title, members)?;
        Ok(map_conv(&c))
    }

    pub fn invite_to_group(
        &self,
        conv_id: Vec<u8>,
        member_ids: Vec<Vec<u8>>,
    ) -> Result<Vec<Vec<u8>>, FfiBlinkError> {
        let mut members = Vec::with_capacity(member_ids.len());
        for m in member_ids {
            members.push(DeviceId::from_slice(&m)?);
        }
        let all = self
            .inner
            .invite_to_group(ConversationId::from_slice(&conv_id)?, members)?;
        Ok(all.into_iter().map(|d| d.as_bytes().to_vec()).collect())
    }

    pub fn rotate_group_key(&self, conv_id: Vec<u8>) -> Result<u64, FfiBlinkError> {
        Ok(self
            .inner
            .rotate_group_key(ConversationId::from_slice(&conv_id)?)?)
    }

    pub fn remove_group_member(
        &self,
        conv_id: Vec<u8>,
        target_id: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, FfiBlinkError> {
        let rem = self.inner.remove_group_member(
            ConversationId::from_slice(&conv_id)?,
            DeviceId::from_slice(&target_id)?,
        )?;
        Ok(rem.into_iter().map(|d| d.as_bytes().to_vec()).collect())
    }

    pub fn leave_group(&self, conv_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .leave_group(ConversationId::from_slice(&conv_id)?)?;
        Ok(())
    }

    pub fn remove_device(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .remove_device(DeviceId::from_slice(&device_id)?)?;
        Ok(())
    }

    pub fn create_pairing_qr(
        &self,
        addr_override: Option<String>,
        allow_self: bool,
    ) -> Result<String, FfiBlinkError> {
        Ok(self.inner.create_pairing_qr(addr_override, allow_self)?)
    }

    pub fn cancel_pairing_qr(&self) {
        self.inner.cancel_pairing_qr();
    }

    pub fn connect_and_pair_via_uri(
        &self,
        uri: String,
        mark_as_self: bool,
    ) -> Result<Vec<u8>, FfiBlinkError> {
        let device_id = self.inner.connect_and_pair_via_uri(&uri, mark_as_self)?;
        Ok(device_id.as_bytes().to_vec())
    }
}
