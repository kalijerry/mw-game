//! `ItemRegistry` 上读写便携折叠储物箱载荷与悬停摘要的便捷方法。

use mw_payload::Payload;

use super::{PortableBoxPayload, PortableBoxSummary};
use crate::item::{ItemRegistry, ItemStack};
use crate::storage::{
    is_portable_box_key, StorageError, PORTABLE_BOX_DOMAIN, STORAGE_PAYLOAD_VERSION,
};

impl ItemRegistry {
    /// 读取便携箱物品堆上的 27 格载荷；无载荷返回 `Ok(None)`。
    pub fn portable_box_contents(
        &self,
        stack: ItemStack,
    ) -> Result<Option<PortableBoxPayload>, StorageError> {
        let Some(payload) = self.payload(stack, PORTABLE_BOX_DOMAIN) else {
            return Ok(None);
        };
        if payload.version != STORAGE_PAYLOAD_VERSION {
            return Err(StorageError::UnknownVersion(payload.version));
        }
        PortableBoxPayload::decode(&payload.bytes).map(Some)
    }

    /// 返回写入便携箱载荷后的新物品堆；`None` 或空箱移除载荷以保持空箱可归并。
    pub fn with_portable_box_contents(
        &self,
        stack: ItemStack,
        contents: Option<&PortableBoxPayload>,
    ) -> Result<ItemStack, StorageError> {
        if !is_portable_box_key(&self.get(stack.item).key) {
            return Err(StorageError::InvalidKey);
        }
        let Some(contents) = contents.filter(|c| !c.is_empty()) else {
            return Ok(self.without_payload(stack, PORTABLE_BOX_DOMAIN));
        };
        let payload = Payload {
            domain: PORTABLE_BOX_DOMAIN.to_owned(),
            version: STORAGE_PAYLOAD_VERSION,
            bytes: contents.encode()?,
        };
        self.with_payload(stack, &payload).map_err(Into::into)
    }

    /// 提取便携箱悬停预览摘要；非便携箱或载荷损坏返回 `None`。
    pub fn portable_box_summary(&self, stack: ItemStack) -> Option<PortableBoxSummary> {
        if !is_portable_box_key(&self.get(stack.item).key) {
            return None;
        }
        let payload = self.portable_box_contents(stack).ok()?;
        let empty = PortableBoxPayload::default();
        Some(payload.as_ref().unwrap_or(&empty).summary(self))
    }
}
