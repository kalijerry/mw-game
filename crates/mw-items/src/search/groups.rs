//! 变体折叠组（`CollapsibleGroup`）：按确定性规则聚合染色/材质/阶位变体，减少目录翻页负担。

use std::collections::{BTreeMap, BTreeSet};

use crate::item::{ItemId, ItemRegistry};

/// 双段变体后缀（优先于单段后缀匹配）。
const TWO_WORD_SUFFIXES: &[&str] = &[
    "light_blue",
    "light_gray",
    "light_grey",
    "dark_gray",
    "dark_grey",
    "nickel_steel",
];

/// 单段颜色、材质或阶位变体后缀。
const ONE_WORD_SUFFIXES: &[&str] = &[
    // 颜色变体
    "white",
    "black",
    "red",
    "green",
    "blue",
    "yellow",
    "orange",
    "purple",
    "pink",
    "cyan",
    "brown",
    "gray",
    "grey",
    "lime",
    "magenta",
    "amber",
    "teal",
    "indigo",
    "violet",
    // 材质变体
    "wood",
    "wooden",
    "stone",
    "flint",
    "bone",
    "copper",
    "tin",
    "bronze",
    "iron",
    "steel",
    "gold",
    "golden",
    "silver",
    "aluminum",
    "titanium",
    "tungsten",
    "lead",
    "nickel",
    "brass",
    "diamond",
    "obsidian",
    "glass",
    "brick",
    "concrete",
    "terracotta",
];

/// 一组同源变体（至少包含 2 个物品）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollapsibleGroup {
    /// 稳定分组键（折叠/展开状态据此缓存）。
    pub group_key: String,
    /// 折叠态展示的组首代表物品。
    pub representative: ItemId,
    /// 组内全部成员（保持目录排序后的顺序）。
    pub members: Vec<ItemId>,
}

/// 经过变体折叠处理后的目录单个格子。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogSlot {
    /// 未归入任何多成员折叠组的独立物品。
    Item(ItemId),
    /// 折叠状态的变体组：显示代表图标与成员总数角标。
    CollapsedGroup {
        /// 稳定分组键。
        group_key: String,
        /// 代表物品编号。
        representative: ItemId,
        /// 组内成员数量。
        count: usize,
    },
    /// 已展开的变体组成员。
    ExpandedMember {
        /// 稳定分组键。
        group_key: String,
        /// 当前格物品编号。
        item: ItemId,
        /// 是否为组首格（展示收起角标）。
        is_head: bool,
        /// 组内成员总数。
        count: usize,
    },
}

impl CatalogSlot {
    /// 返回该格展示的主物品编号。
    pub const fn item_id(&self) -> ItemId {
        match *self {
            Self::Item(id)
            | Self::CollapsedGroup {
                representative: id, ..
            }
            | Self::ExpandedMember { item: id, .. } => id,
        }
    }

    /// 若该格属于变体折叠组，返回其稳定分组键。
    pub fn group_key(&self) -> Option<&str> {
        match self {
            Self::Item(_) => None,
            Self::CollapsedGroup { group_key, .. } | Self::ExpandedMember { group_key, .. } => {
                Some(group_key)
            }
        }
    }
}

fn is_tier_suffix(s: &str) -> bool {
    if let Some(d) = s.strip_prefix('t') {
        return d.len() == 1 && d.as_bytes()[0].is_ascii_digit();
    }
    if let Some(d) = s.strip_prefix("mk") {
        return d.len() == 1 && d.as_bytes()[0].is_ascii_digit();
    }
    false
}

/// 按确定性规则推导物品的变体分组键；不属于已知变体命名则返回 `None`。
pub fn variant_group_key(key: &str, explicit: Option<&str>) -> Option<String> {
    if let Some(g) = explicit.map(str::trim).filter(|g| !g.is_empty()) {
        return Some(g.to_owned());
    }
    let (ns_prefix, bare) = match key.split_once(':') {
        Some((ns, rest)) => (format!("{ns}:"), rest),
        None => (String::new(), key),
    };
    for suffix in TWO_WORD_SUFFIXES {
        if let Some(base) = bare.strip_suffix(suffix).and_then(|s| s.strip_suffix('_')) {
            if base.len() >= 2 {
                return Some(format!("{ns_prefix}{base}"));
            }
        }
    }
    let (base, tail) = bare.rsplit_once('_')?;
    if base.len() < 2 {
        return None;
    }
    if is_tier_suffix(tail) || ONE_WORD_SUFFIXES.contains(&tail) {
        return Some(format!("{ns_prefix}{base}"));
    }
    None
}

/// 从已排序的物品列表中提取全部至少包含 2 个成员的变体折叠组。
pub fn collect_groups(
    reg: &ItemRegistry,
    items: &[ItemId],
    explicit_groups: &BTreeMap<String, String>,
) -> Vec<CollapsibleGroup> {
    let mut order: Vec<String> = Vec::new();
    let mut buckets: BTreeMap<String, Vec<ItemId>> = BTreeMap::new();
    for &id in items {
        let key = &reg.get(id).key;
        let explicit = explicit_groups.get(key).map(String::as_str);
        if let Some(group_key) = variant_group_key(key, explicit) {
            let entry = buckets.entry(group_key.clone()).or_insert_with(|| {
                order.push(group_key);
                Vec::new()
            });
            entry.push(id);
        }
    }
    order
        .into_iter()
        .filter_map(|group_key| {
            let members = buckets.remove(&group_key)?;
            (members.len() >= 2).then(|| CollapsibleGroup {
                group_key,
                representative: members[0],
                members,
            })
        })
        .collect()
}

/// 将已排序的物品列表折叠为目录格子；搜索命中时传 `auto_expand = true` 自动展开。
pub fn build_catalog_slots(
    reg: &ItemRegistry,
    items: &[ItemId],
    explicit_groups: &BTreeMap<String, String>,
    expanded: &BTreeSet<String>,
    auto_expand: bool,
) -> Vec<CatalogSlot> {
    let mut buckets: BTreeMap<String, Vec<ItemId>> = BTreeMap::new();
    for &id in items {
        let key = &reg.get(id).key;
        let explicit = explicit_groups.get(key).map(String::as_str);
        if let Some(gk) = variant_group_key(key, explicit) {
            buckets.entry(gk).or_default().push(id);
        }
    }
    let mut emitted: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for &id in items {
        let key = &reg.get(id).key;
        let explicit = explicit_groups.get(key).map(String::as_str);
        let Some(gk) = variant_group_key(key, explicit) else {
            out.push(CatalogSlot::Item(id));
            continue;
        };
        let Some(members) = buckets.get(&gk) else {
            out.push(CatalogSlot::Item(id));
            continue;
        };
        if members.len() < 2 {
            out.push(CatalogSlot::Item(id));
            continue;
        }
        if !emitted.insert(gk.clone()) {
            continue;
        }
        let count = members.len();
        if auto_expand || expanded.contains(&gk) {
            for (idx, &member) in members.iter().enumerate() {
                out.push(CatalogSlot::ExpandedMember {
                    group_key: gk.clone(),
                    item: member,
                    is_head: idx == 0,
                    count,
                });
            }
        } else {
            out.push(CatalogSlot::CollapsedGroup {
                group_key: gk,
                representative: members[0],
                count,
            });
        }
    }
    out
}
