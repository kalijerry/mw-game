//! 收纳袋载荷二进制编解码与 `ItemRegistry` 便捷方法。

use mw_payload::{Payload, Reader, Writer, MAX_BYTES};

use super::{BundleContents, BundleEntry, BundleSummary};
use crate::item::{ItemRegistry, ItemStack};
use crate::storage::{
    is_bundle_key, read_data_map, write_data_map, StorageError, BUNDLE_DOMAIN, BUNDLE_MAX_WEIGHT,
    STORAGE_PAYLOAD_VERSION,
};

impl BundleContents {
    /// 编码为版本 1 二进制载荷字节（超出 [`MAX_BYTES`] 报错）。
    pub fn encode(&self) -> Result<Vec<u8>, StorageError> {
        let mut w = Writer::new();
        w.u32(self.selected() as u32);
        w.u32(self.entries.len() as u32);
        for entry in &self.entries {
            if !Self::can_hold_key(&entry.key) {
                return Err(StorageError::NestingForbidden);
            }
            if entry.count == 0 {
                return Err(StorageError::InvalidCount);
            }
            w.str(&entry.key).u32(entry.count);
            write_data_map(&mut w, &entry.data)?;
        }
        let bytes = w.finish();
        if bytes.len() > MAX_BYTES {
            return Err(StorageError::TooLarge(bytes.len()));
        }
        Ok(bytes)
    }

    /// 从版本 1 二进制载荷解码并校验防套娃、计数与尾字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        if bytes.len() > MAX_BYTES {
            return Err(StorageError::TooLarge(bytes.len()));
        }
        let mut r = Reader::new(bytes);
        let selected = r.u32()? as usize;
        let len = r.u32()? as usize;
        if len > BUNDLE_MAX_WEIGHT as usize {
            return Err(StorageError::WeightExceeded);
        }
        let mut entries = Vec::with_capacity(len);
        let mut total_count = 0u32;
        for _ in 0..len {
            let key = r.str()?;
            if key.is_empty() {
                return Err(StorageError::InvalidKey);
            }
            if !Self::can_hold_key(&key) {
                return Err(StorageError::NestingForbidden);
            }
            let count = r.u32()?;
            if count == 0 || count > BUNDLE_MAX_WEIGHT {
                return Err(StorageError::InvalidCount);
            }
            total_count = total_count
                .checked_add(count)
                .filter(|&n| n <= BUNDLE_MAX_WEIGHT)
                .ok_or(StorageError::WeightExceeded)?;
            let data = read_data_map(&mut r)?;
            entries.push(BundleEntry { key, count, data });
        }
        if r.remaining() != 0 {
            return Err(StorageError::Truncated);
        }
        let clamped = if entries.is_empty() {
            0
        } else {
            selected.min(entries.len() - 1)
        };
        Ok(Self {
            entries,
            selected: clamped,
        })
    }
}

impl ItemRegistry {
    /// 读取收纳袋物品堆上的载荷内容；无载荷返回 `Ok(None)`。
    pub fn bundle_contents(
        &self,
        stack: ItemStack,
    ) -> Result<Option<BundleContents>, StorageError> {
        let Some(payload) = self.payload(stack, BUNDLE_DOMAIN) else {
            return Ok(None);
        };
        if payload.version != STORAGE_PAYLOAD_VERSION {
            return Err(StorageError::UnknownVersion(payload.version));
        }
        BundleContents::decode(&payload.bytes).map(Some)
    }

    /// 返回写入了收纳袋内容的新堆（空内容会移除载荷以保持可合并身份一致）。
    pub fn with_bundle_contents(
        &self,
        stack: ItemStack,
        contents: &BundleContents,
    ) -> Result<ItemStack, StorageError> {
        if !is_bundle_key(&self.get(stack.item).key) {
            return Err(StorageError::InvalidKey);
        }
        if contents.is_empty() {
            return Ok(self.without_payload(stack, BUNDLE_DOMAIN));
        }
        let payload = Payload {
            domain: BUNDLE_DOMAIN.to_owned(),
            version: STORAGE_PAYLOAD_VERSION,
            bytes: contents.encode()?,
        };
        self.with_payload(stack, &payload).map_err(Into::into)
    }

    /// 原子向收纳袋堆中装入 `incoming`，返回 `(更新后的收纳袋, 未装入余量)`。
    pub fn bundle_insert(
        &self,
        bundle: ItemStack,
        incoming: ItemStack,
    ) -> Result<(ItemStack, Option<ItemStack>), StorageError> {
        if !is_bundle_key(&self.get(bundle.item).key) {
            return Err(StorageError::InvalidKey);
        }
        if bundle.count != 1 {
            return Err(StorageError::InvalidCount);
        }
        let mut contents = self.bundle_contents(bundle)?.unwrap_or_default();
        let (_, rest) = contents.insert_stack(self, incoming)?;
        let updated = self.with_bundle_contents(bundle, &contents)?;
        Ok((updated, rest))
    }

    /// 从收纳袋取出当前滚轮选中堆叠，返回 `(更新后的收纳袋, 取出的物品堆)`。
    pub fn bundle_take_selected(
        &self,
        bundle: ItemStack,
    ) -> Result<(ItemStack, Option<ItemStack>), StorageError> {
        if !is_bundle_key(&self.get(bundle.item).key) {
            return Err(StorageError::InvalidKey);
        }
        if bundle.count != 1 {
            return Err(StorageError::InvalidCount);
        }
        let Some(mut contents) = self.bundle_contents(bundle)? else {
            return Ok((bundle, None));
        };
        let taken = contents.take_selected(self);
        let updated = self.with_bundle_contents(bundle, &contents)?;
        Ok((updated, taken))
    }

    /// 滚轮切换收纳袋内当前选中条目索引，返回更新后的收纳袋堆。
    pub fn bundle_scroll(&self, bundle: ItemStack, delta: i32) -> Result<ItemStack, StorageError> {
        if !is_bundle_key(&self.get(bundle.item).key) {
            return Err(StorageError::InvalidKey);
        }
        if bundle.count != 1 {
            return Err(StorageError::InvalidCount);
        }
        let Some(mut contents) = self.bundle_contents(bundle)? else {
            return Ok(bundle);
        };
        contents.scroll(delta);
        self.with_bundle_contents(bundle, &contents)
    }

    /// 提取收纳袋悬停预览摘要；非收纳袋或载荷损坏时返回 `None`。
    pub fn bundle_summary(&self, stack: ItemStack) -> Option<BundleSummary> {
        if !is_bundle_key(&self.get(stack.item).key) {
            return None;
        }
        let contents = self.bundle_contents(stack).ok()?.unwrap_or_default();
        Some(contents.summary(self))
    }
}
