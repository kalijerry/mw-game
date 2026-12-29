//! 16 色便携折叠储物箱的 27 格载荷编解码、防套娃校验与悬停摘要。

use std::collections::BTreeMap;

use mw_payload::{BlockEntityPayload, ItemKeys, PayloadError, Reader, Writer, MAX_BYTES};

use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::storage::{
    is_portable_box_key, read_data_map, write_data_map, StorageError, PORTABLE_BOX_DOMAIN,
    PORTABLE_BOX_SLOTS, STORAGE_PAYLOAD_VERSION,
};

mod registry;

/// 悬停提示最多直接列出的物品种类数。
pub const PORTABLE_PREVIEW_LIMIT: usize = 5;

/// 便携折叠储物箱中的单个非空槽位记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortableBoxSlot {
    /// 槽位下标（0..27）。
    pub slot: u8,
    /// 稳定物品键。
    pub key: String,
    /// 件数（恒为正数）。
    pub count: u32,
    /// 完整附加数据（保留耐久、铭刻与收纳袋内容等）。
    pub data: BTreeMap<String, Vec<u8>>,
}

/// 界面悬停提示用的便携折叠储物箱摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortableBoxSummary {
    /// 已占用槽位数。
    pub filled_slots: usize,
    /// 总槽位数（固定 27）。
    pub total_slots: usize,
    /// 前若干条可见预览项 `(物品编号, 合并总件数)`。
    pub preview: Vec<(ItemId, u32)>,
    /// 超出预览条数上限的其余物品种类数。
    pub hidden_kinds: usize,
}

/// 便携折叠储物箱 27 格内容的稳定载荷表示。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PortableBoxPayload {
    /// 非空槽位，严格按 `slot` 升序排列且不含嵌套便携箱。
    pub slots: Vec<PortableBoxSlot>,
}

impl PortableBoxPayload {
    /// 判断某物品键是否允许放入便携储物箱（禁止套娃放入自身或其他便携箱）。
    pub fn can_hold_item_key(key: &str) -> bool {
        !key.is_empty() && !is_portable_box_key(key)
    }

    /// 是否为空箱。
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// 从运行期槽位切片构建载荷；全部为空时返回 `Ok(None)`（不写载荷）。
    pub fn from_slots(
        reg: &ItemRegistry,
        slots: &[Option<ItemStack>],
    ) -> Result<Option<Self>, StorageError> {
        if slots.len() > PORTABLE_BOX_SLOTS {
            return Err(StorageError::SlotOutOfRange);
        }
        let mut out = Vec::new();
        for (idx, cell) in slots.iter().enumerate() {
            let Some(stack) = cell else { continue };
            if stack.count == 0 {
                return Err(StorageError::InvalidCount);
            }
            let key = reg.get(stack.item).key.clone();
            if !Self::can_hold_item_key(&key) {
                return Err(StorageError::NestingForbidden);
            }
            let data = stack
                .data
                .and_then(|d| reg.try_item_data(d))
                .map(|m| (*m).clone())
                .unwrap_or_default();
            out.push(PortableBoxSlot {
                slot: idx as u8,
                key,
                count: stack.count,
                data,
            });
        }
        if out.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Self { slots: out }))
        }
    }

    /// 将载荷还原为固定 27 格槽位向量；不认识的物品键跳过该槽以保留其余物资。
    pub fn into_slots(&self, reg: &ItemRegistry) -> Result<Vec<Option<ItemStack>>, StorageError> {
        let mut slots = vec![None; PORTABLE_BOX_SLOTS];
        let mut prev: Option<u8> = None;
        for entry in &self.slots {
            if usize::from(entry.slot) >= PORTABLE_BOX_SLOTS {
                return Err(StorageError::SlotOutOfRange);
            }
            if prev.is_some_and(|p| entry.slot <= p) {
                return Err(StorageError::DuplicateSlot);
            }
            prev = Some(entry.slot);
            if !Self::can_hold_item_key(&entry.key) {
                return Err(StorageError::NestingForbidden);
            }
            if entry.count == 0 {
                return Err(StorageError::InvalidCount);
            }
            let Some(item) = reg.id(&entry.key) else {
                continue;
            };
            let data = reg.intern_data(entry.data.clone());
            slots[usize::from(entry.slot)] = Some(ItemStack {
                item,
                count: entry.count,
                data,
            });
        }
        Ok(slots)
    }

    /// 编码为版本 1 二进制载荷字节（仅校验结构与防套娃，不拦截 [`MAX_BYTES`]）。
    fn encode_unbounded(&self) -> Result<Vec<u8>, StorageError> {
        let mut w = Writer::new();
        w.u32(self.slots.len() as u32);
        let mut prev: Option<u8> = None;
        for entry in &self.slots {
            if usize::from(entry.slot) >= PORTABLE_BOX_SLOTS {
                return Err(StorageError::SlotOutOfRange);
            }
            if prev.is_some_and(|p| entry.slot <= p) {
                return Err(StorageError::DuplicateSlot);
            }
            prev = Some(entry.slot);
            if !Self::can_hold_item_key(&entry.key) {
                return Err(StorageError::NestingForbidden);
            }
            if entry.count == 0 {
                return Err(StorageError::InvalidCount);
            }
            w.u8(entry.slot).str(&entry.key).u32(entry.count);
            write_data_map(&mut w, &entry.data)?;
        }
        Ok(w.finish())
    }

    /// 编码为版本 1 二进制载荷字节（校验防套娃、升序槽位与字节上限）。
    pub fn encode(&self) -> Result<Vec<u8>, StorageError> {
        let bytes = self.encode_unbounded()?;
        if bytes.len() > MAX_BYTES {
            return Err(StorageError::TooLarge(bytes.len()));
        }
        Ok(bytes)
    }

    /// 解码并校验便携箱载荷。
    pub fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        if bytes.len() > MAX_BYTES {
            return Err(StorageError::TooLarge(bytes.len()));
        }
        let mut r = Reader::new(bytes);
        let len = r.u32()? as usize;
        if len > PORTABLE_BOX_SLOTS {
            return Err(StorageError::SlotOutOfRange);
        }
        let mut slots = Vec::with_capacity(len);
        let mut prev: Option<u8> = None;
        for _ in 0..len {
            let slot = r.u8()?;
            if usize::from(slot) >= PORTABLE_BOX_SLOTS {
                return Err(StorageError::SlotOutOfRange);
            }
            if prev.is_some_and(|p| slot <= p) {
                return Err(StorageError::DuplicateSlot);
            }
            prev = Some(slot);
            let key = r.str()?;
            if key.is_empty() {
                return Err(StorageError::InvalidKey);
            }
            if !Self::can_hold_item_key(&key) {
                return Err(StorageError::NestingForbidden);
            }
            let count = r.u32()?;
            if count == 0 {
                return Err(StorageError::InvalidCount);
            }
            let data = read_data_map(&mut r)?;
            slots.push(PortableBoxSlot {
                slot,
                key,
                count,
                data,
            });
        }
        if r.remaining() != 0 {
            return Err(StorageError::Truncated);
        }
        Ok(Self { slots })
    }

    /// 生成供悬停预览使用的摘要（合并同种物品并限制前 5 行）。
    pub fn summary(&self, reg: &ItemRegistry) -> PortableBoxSummary {
        let mut merged: Vec<(ItemId, u32)> = Vec::new();
        for entry in &self.slots {
            let Some(item) = reg.id(&entry.key) else {
                continue;
            };
            match merged.iter_mut().find(|(id, _)| *id == item) {
                Some((_, total)) => *total = total.saturating_add(entry.count),
                None => merged.push((item, entry.count)),
            }
        }
        let hidden_kinds = merged.len().saturating_sub(PORTABLE_PREVIEW_LIMIT);
        merged.truncate(PORTABLE_PREVIEW_LIMIT);
        PortableBoxSummary {
            filled_slots: self.slots.len(),
            total_slots: PORTABLE_BOX_SLOTS,
            preview: merged,
            hidden_kinds,
        }
    }
}

impl BlockEntityPayload for PortableBoxPayload {
    fn domain(&self) -> &'static str {
        PORTABLE_BOX_DOMAIN
    }

    fn version(&self) -> u8 {
        STORAGE_PAYLOAD_VERSION
    }

    fn export(&self, _keys: &dyn ItemKeys) -> Option<Vec<u8>> {
        if self.is_empty() {
            None
        } else {
            // 不吞掉编码错误：超 MAX_BYTES 交由 export_payload 显式报错，
            // 非空箱校验失败也不回退成 None，防止被误判为空箱并抹除载荷。
            Some(self.encode_unbounded().unwrap_or_default())
        }
    }

    fn import(
        &mut self,
        version: u8,
        bytes: &[u8],
        _keys: &dyn ItemKeys,
    ) -> Result<(), PayloadError> {
        if version > STORAGE_PAYLOAD_VERSION {
            return Err(PayloadError::UnknownVersion(version));
        }
        if version != STORAGE_PAYLOAD_VERSION {
            return Err(PayloadError::Invalid(format!("不支持的版本 {version}")));
        }
        let decoded = Self::decode(bytes).map_err(|e| PayloadError::Invalid(e.to_string()))?;
        *self = decoded;
        Ok(())
    }
}
