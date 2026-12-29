//! 16 色收纳袋的内容模型、滚轮选择与守恒存取规则。

use std::collections::BTreeMap;

use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::storage::{
    bundle_item_weight, is_bundle_key, is_portable_box_key, StorageError, BUNDLE_MAX_WEIGHT,
};

mod codec;

/// 收纳袋中的单个物品条目（使用稳定键与完整附加数据）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleEntry {
    /// 稳定物品键。
    pub key: String,
    /// 件数（恒为正数）。
    pub count: u32,
    /// 完整附加数据，保证工具耐久与铭刻词条不丢失。
    pub data: BTreeMap<String, Vec<u8>>,
}

/// 界面悬停提示用的收纳袋摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleSummary {
    /// 当前已占权重。
    pub used_weight: u32,
    /// 最大总权重（固定 64）。
    pub max_weight: u32,
    /// 当前滚轮选中的条目下标。
    pub selected: usize,
    /// 可识别条目的 `(物品编号, 件数)` 列表，按袋内顺序排列。
    pub entries: Vec<(ItemId, u32)>,
}

/// 收纳袋的完整内容与当前滚轮选中索引。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BundleContents {
    pub(crate) entries: Vec<BundleEntry>,
    pub(crate) selected: usize,
}

impl BundleContents {
    /// 创建空收纳袋。
    pub fn new() -> Self {
        Self::default()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 只读查看全部条目。
    pub fn entries(&self) -> &[BundleEntry] {
        &self.entries
    }

    /// 当前选中下标（空袋时为 0）。
    pub fn selected(&self) -> usize {
        if self.entries.is_empty() {
            0
        } else {
            self.selected.min(self.entries.len() - 1)
        }
    }

    /// 当前选中的条目。
    pub fn selected_entry(&self) -> Option<&BundleEntry> {
        self.entries.get(self.selected())
    }

    /// 判断某物品键是否允许装入收纳袋（禁止套娃装入收纳袋或便携储物箱）。
    pub fn can_hold_key(key: &str) -> bool {
        !key.is_empty() && !is_bundle_key(key) && !is_portable_box_key(key)
    }

    /// 计算袋内全部条目占用的总权重（未知物品保守按上限计，避免超容）。
    pub fn used_weight(&self, reg: &ItemRegistry) -> u32 {
        self.entries.iter().fold(0u32, |acc, entry| {
            let unit = reg.id(&entry.key).map_or(BUNDLE_MAX_WEIGHT, |id| {
                bundle_item_weight(reg.get(id).max_stack)
            });
            acc.saturating_add(unit.saturating_mul(entry.count))
        })
    }

    /// 当前剩余可用权重。
    pub fn remaining_weight(&self, reg: &ItemRegistry) -> u32 {
        BUNDLE_MAX_WEIGHT.saturating_sub(self.used_weight(reg))
    }

    /// 尝试装入一堆物品，返回 `(实际装入件数, 剩余物品堆)`，严格守恒。
    ///
    /// 禁止套娃装入收纳袋或便携箱；当容量不足时仅装入能放下的最大件数。
    pub fn insert_stack(
        &mut self,
        reg: &ItemRegistry,
        stack: ItemStack,
    ) -> Result<(u32, Option<ItemStack>), StorageError> {
        if stack.count == 0 {
            return Err(StorageError::InvalidCount);
        }
        let def = reg.get(stack.item);
        if !Self::can_hold_key(&def.key) {
            return Err(StorageError::NestingForbidden);
        }
        let unit = bundle_item_weight(def.max_stack);
        let fit = self.remaining_weight(reg) / unit;
        let put = stack.count.min(fit);
        if put == 0 {
            return Ok((0, Some(stack)));
        }
        let data = stack
            .data
            .and_then(|d| reg.try_item_data(d))
            .map(|m| (*m).clone())
            .unwrap_or_default();
        if let Some(pos) = self
            .entries
            .iter()
            .position(|e| e.key == def.key && e.data == data)
        {
            self.entries[pos].count = self.entries[pos].count.saturating_add(put);
            self.selected = pos;
        } else {
            self.entries.push(BundleEntry {
                key: def.key.clone(),
                count: put,
                data,
            });
            self.selected = self.entries.len() - 1;
        }
        let rest = (stack.count > put).then(|| stack.with_count(stack.count - put));
        Ok((put, rest))
    }

    /// 滚轮切换当前选中条目，首尾循环；空袋无副作用。
    pub fn scroll(&mut self, delta: i32) {
        if self.entries.is_empty() {
            self.selected = 0;
            return;
        }
        let len = self.entries.len() as i64;
        let next = (self.selected() as i64 + i64::from(delta)).rem_euclid(len);
        self.selected = next as usize;
    }

    /// 取出当前选中堆叠（若数量超过当前注册表单格上限，则取满一格并保留余量）。
    pub fn take_selected(&mut self, reg: &ItemRegistry) -> Option<ItemStack> {
        if self.entries.is_empty() {
            return None;
        }
        let idx = self.selected();
        let item = reg.id(&self.entries[idx].key)?;
        let cap = reg.max_stack(item);
        let take = self.entries[idx].count.min(cap);
        let data = reg.intern_data(self.entries[idx].data.clone());
        let out = ItemStack {
            item,
            count: take,
            data,
        };
        if self.entries[idx].count <= take {
            self.entries.remove(idx);
            if idx >= self.entries.len() && !self.entries.is_empty() {
                self.selected = self.entries.len() - 1;
            } else if self.entries.is_empty() {
                self.selected = 0;
            }
        } else {
            self.entries[idx].count -= take;
        }
        Some(out)
    }

    /// 生成供悬停预览绘制使用的摘要快照。
    pub fn summary(&self, reg: &ItemRegistry) -> BundleSummary {
        let entries = self
            .entries
            .iter()
            .filter_map(|e| Some((reg.id(&e.key)?, e.count)))
            .collect();
        BundleSummary {
            used_weight: self.used_weight(reg),
            max_weight: BUNDLE_MAX_WEIGHT,
            selected: self.selected(),
            entries,
        }
    }
}
