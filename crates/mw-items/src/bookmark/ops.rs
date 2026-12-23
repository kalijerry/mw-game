//! [`BookmarkStore`] 的纯函数序列化、增删改查与旧版收藏迁移操作。

use super::{
    BookmarkEntry, BookmarkError, BookmarkStore, GroupMode, RecipeGroup, BOOKMARK_STORE_VERSION,
    DEFAULT_GROUP_ID, MAX_BATCH_MULTIPLIER, MAX_SEARCH_HISTORY, MIN_BATCH_MULTIPLIER,
};
use std::collections::BTreeMap;

impl BookmarkStore {
    /// 创建空收藏仓库。
    pub fn new() -> Self {
        Self {
            version: BOOKMARK_STORE_VERSION,
            groups: Vec::new(),
            preferred: BTreeMap::new(),
            search_history: Vec::new(),
        }
    }

    /// 是否不包含任何分组、首选配方或搜索历史。
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.preferred.is_empty() && self.search_history.is_empty()
    }

    /// 将全部字段收敛到合法范围。
    pub fn clamped(mut self) -> Self {
        self.groups = self.groups.into_iter().map(RecipeGroup::clamped).collect();
        self.preferred
            .retain(|k, v| !k.trim().is_empty() && !v.trim().is_empty());
        self.search_history.truncate(MAX_SEARCH_HISTORY);
        self
    }

    /// 序列化为确定性 JSON 字符串（键序固定，相同输入产出相同字节）。
    pub fn to_json(&self) -> String {
        let clean = self.clone().clamped();
        serde_json::to_string_pretty(&clean).expect("bookmark store must serialize")
    }

    /// 从 JSON 解析并校验版本与边界。
    pub fn from_json(text: &str) -> Result<Self, BookmarkError> {
        let store: Self =
            serde_json::from_str(text).map_err(|e| BookmarkError::InvalidJson(e.to_string()))?;
        if store.version != BOOKMARK_STORE_VERSION {
            return Err(BookmarkError::UnsupportedVersion {
                found: store.version,
                expected: BOOKMARK_STORE_VERSION,
            });
        }
        Ok(store.clamped())
    }

    /// 按分组标识查找只读引用。
    pub fn group(&self, group_id: &str) -> Option<&RecipeGroup> {
        self.groups.iter().find(|g| g.id == group_id)
    }

    /// 按分组标识查找可变引用。
    pub fn group_mut(&mut self, group_id: &str) -> Option<&mut RecipeGroup> {
        self.groups.iter_mut().find(|g| g.id == group_id)
    }

    fn ensure_target_group(&mut self, group_id: Option<&str>) -> usize {
        if let Some(id) = group_id {
            if let Some(idx) = self.groups.iter().position(|g| g.id == id) {
                return idx;
            }
            self.groups
                .push(RecipeGroup::new(id, id, GroupMode::ListMode));
            return self.groups.len() - 1;
        }
        if let Some(idx) = self.groups.iter().position(|g| g.id == DEFAULT_GROUP_ID) {
            return idx;
        }
        if !self.groups.is_empty() {
            return 0;
        }
        self.groups.push(RecipeGroup::new(
            DEFAULT_GROUP_ID,
            DEFAULT_GROUP_ID,
            GroupMode::ListMode,
        ));
        self.groups.len() - 1
    }

    /// 切换指定分组内的物品收藏状态；已存在则移除并返回 `false`，否则追加并返回 `true`。
    pub fn toggle_item(&mut self, group_id: Option<&str>, item_key: &str) -> bool {
        let key = item_key.trim();
        if key.is_empty() {
            return false;
        }
        let idx = self.ensure_target_group(group_id);
        let entries = &mut self.groups[idx].entries;
        if let Some(pos) = entries.iter().position(
            |e| matches!(e, BookmarkEntry::PinnedItem { item_key, .. } if item_key == key),
        ) {
            entries.remove(pos);
            false
        } else {
            entries.push(BookmarkEntry::PinnedItem {
                item_key: key.to_owned(),
                target_count: MIN_BATCH_MULTIPLIER,
            });
            true
        }
    }

    /// 向指定分组追加或更新一条收藏配方；若同配方已存在则更新数量与锁定原料。
    pub fn add_saved_recipe(
        &mut self,
        group_id: Option<&str>,
        recipe_id: &str,
        output_key: &str,
        target_count: u32,
        pinned_inputs: BTreeMap<u16, String>,
    ) -> bool {
        let (rid, out) = (recipe_id.trim(), output_key.trim());
        if rid.is_empty() || out.is_empty() {
            return false;
        }
        let idx = self.ensure_target_group(group_id);
        let entry = BookmarkEntry::SavedRecipe {
            recipe_id: rid.to_owned(),
            output_key: out.to_owned(),
            target_count: target_count.max(MIN_BATCH_MULTIPLIER),
            pinned_inputs,
        };
        let entries = &mut self.groups[idx].entries;
        if let Some(existing) = entries
            .iter_mut()
            .find(|e| matches!(e, BookmarkEntry::SavedRecipe { recipe_id, .. } if recipe_id == rid))
        {
            *existing = entry;
        } else {
            entries.push(entry);
        }
        true
    }

    /// 创建新配方组并返回确定的唯一分组标识。
    pub fn create_group(&mut self, name: impl Into<String>, mode: GroupMode) -> String {
        let name = name.into();
        let id = (1u32..)
            .map(|n| format!("group-{n}"))
            .find(|cand| self.groups.iter().all(|g| g.id != *cand))
            .expect("unbounded group id");
        let label = if name.trim().is_empty() {
            id.clone()
        } else {
            name
        };
        self.groups.push(RecipeGroup::new(id.clone(), label, mode));
        id
    }

    /// 按标识删除配方组；删除成功返回 `true`。
    pub fn remove_group(&mut self, group_id: &str) -> bool {
        let Some(pos) = self.groups.iter().position(|g| g.id == group_id) else {
            return false;
        };
        self.groups.remove(pos);
        true
    }

    /// 在组内或跨组移动条目，目标索引自动收敛到合法区间。
    pub fn move_entry(
        &mut self,
        from_group: &str,
        from_idx: usize,
        to_group: &str,
        to_idx: usize,
    ) -> bool {
        let Some(src) = self.groups.iter().position(|g| g.id == from_group) else {
            return false;
        };
        let Some(dst) = self.groups.iter().position(|g| g.id == to_group) else {
            return false;
        };
        if from_idx >= self.groups[src].entries.len() {
            return false;
        }
        let entry = self.groups[src].entries.remove(from_idx);
        let insert_at = to_idx.min(self.groups[dst].entries.len());
        self.groups[dst].entries.insert(insert_at, entry);
        true
    }

    /// 设置配方组批量倍数（自动钳制到 `1..=9999`）；未找到分组返回 `false`。
    pub fn scale_group_count(&mut self, group_id: &str, multiplier: u32) -> bool {
        let Some(group) = self.group_mut(group_id) else {
            return false;
        };
        group.batch_multiplier = multiplier.clamp(MIN_BATCH_MULTIPLIER, MAX_BATCH_MULTIPLIER);
        true
    }

    /// 登记或覆盖某目标物品的首选配方。
    pub fn set_preferred(&mut self, output_key: impl Into<String>, recipe_id: impl Into<String>) {
        let (out, rid) = (output_key.into(), recipe_id.into());
        if !out.trim().is_empty() && !rid.trim().is_empty() {
            self.preferred.insert(out, rid);
        }
    }

    /// 推入一条搜索历史：去重并置顶，超出 [`MAX_SEARCH_HISTORY`] 时淘汰最旧项。
    pub fn push_search_history(&mut self, query: &str) {
        let q = query.trim();
        if q.is_empty() {
            return;
        }
        self.search_history.retain(|item| item != q);
        self.search_history.insert(0, q.to_owned());
        self.search_history.truncate(MAX_SEARCH_HISTORY);
    }

    /// 列出全部收藏条目涉及的去重物品键，保持首次出现顺序。
    pub fn legacy_item_keys(&self) -> Vec<String> {
        let mut out = Vec::new();
        for group in &self.groups {
            for entry in &group.entries {
                let key = entry.item_key();
                if !out.iter().any(|k: &String| k == key) {
                    out.push(key.to_owned());
                }
            }
        }
        out
    }

    /// 由旧版 `Settings.bookmarks` 物品键列表无损迁移出默认清单分组（自动去重与跳空）。
    pub fn migrate_legacy_keys(keys: &[String]) -> Self {
        let mut store = Self::new();
        let mut entries = Vec::new();
        for raw in keys {
            let key = raw.trim();
            if key.is_empty() || entries.iter().any(|e: &BookmarkEntry| e.item_key() == key) {
                continue;
            }
            entries.push(BookmarkEntry::PinnedItem {
                item_key: key.to_owned(),
                target_count: MIN_BATCH_MULTIPLIER,
            });
        }
        if !entries.is_empty() {
            let mut group =
                RecipeGroup::new(DEFAULT_GROUP_ID, DEFAULT_GROUP_ID, GroupMode::ListMode);
            group.entries = entries;
            store.groups.push(group);
        }
        store
    }
}
