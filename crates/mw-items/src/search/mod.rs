//! 配方图鉴纯规则检索、可合成实时筛选、排序与变体折叠索引。
//!
//! 仅依赖标准库与 `mw-items` 自身注册表，无墙钟、无 IO、无线程，单机与联机结果完全一致。

pub mod craftable;
pub mod groups;
pub mod meta;
pub mod query;
pub mod regex;
mod regex_parse;

pub use craftable::{CraftabilityCache, CraftableFilter};
pub use groups::{
    build_catalog_slots, collect_groups, variant_group_key, CatalogSlot, CollapsibleGroup,
};
pub use meta::{pack_of, ItemSearchMeta, DEFAULT_PACK};
pub use query::{Clause, Predicate, SearchQuery};
pub use regex::{BoundedRegex, RegexError, MAX_REGEX_LEN, MAX_REGEX_STEPS};

use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry};
use crate::recipe::RecipeRegistry;
use crate::stations::FluidRecipe;

/// 目录排序模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CatalogSort {
    /// 默认顺序：按类别与标识排序（非空单关键词搜索时精确命中排最前）。
    #[default]
    Registry,
    /// 按本地化名称字母序排序。
    Name,
    /// 按所属内容包与名称排序。
    Pack,
    /// 当前可做物品优先（直接可做 > 连锁可做 > 暂不可做）。
    CraftableFirst,
}

impl CatalogSort {
    /// 按固定顺序轮换排序模式。
    pub const fn next(self) -> Self {
        match self {
            Self::Registry => Self::Name,
            Self::Name => Self::Pack,
            Self::Pack => Self::CraftableFirst,
            Self::CraftableFirst => Self::Registry,
        }
    }
}

/// 为整张物品注册表构建只读检索元数据表（下标与 `ItemId.0` 对齐）。
pub fn build_meta_table(
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    fluids: &[FluidRecipe],
    mut name_of: impl FnMut(ItemId) -> String,
    mut tooltip_of: impl FnMut(ItemId) -> String,
) -> Vec<ItemSearchMeta> {
    reg.ids()
        .map(|id| {
            let def = reg.get(id);
            ItemSearchMeta::from_context(def, id, recipes, fluids, name_of(id), tooltip_of(id))
        })
        .collect()
}

/// 执行高级语法过滤、实时可合成筛选与排序，返回命中物品编号列表。
#[allow(clippy::too_many_arguments)]
pub fn filter_and_sort(
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    inv: &Inventory,
    meta: &[ItemSearchMeta],
    query: &SearchQuery,
    filter: CraftableFilter,
    sort: CatalogSort,
    marks: &[String],
    cache: &mut CraftabilityCache,
) -> Vec<ItemId> {
    let need_chain = filter == CraftableFilter::ChainOnly || sort == CatalogSort::CraftableFirst;
    if filter != CraftableFilter::All || sort == CatalogSort::CraftableFirst {
        cache.sync(recipes, inv, need_chain);
    }
    let mut found: Vec<ItemId> = reg
        .ids()
        .filter(|&id| {
            let def = reg.get(id);
            let ok = match meta.get(id.0 as usize) {
                Some(entry) => query.matches(def, entry),
                None => query.matches(def, &ItemSearchMeta::from_def(def)),
            };
            ok && cache.matches(id, filter)
        })
        .collect();
    sort_items(reg, meta, query, sort, marks, cache, &mut found);
    found
}

fn sort_items(
    reg: &ItemRegistry,
    meta: &[ItemSearchMeta],
    query: &SearchQuery,
    sort: CatalogSort,
    marks: &[String],
    cache: &CraftabilityCache,
    found: &mut Vec<ItemId>,
) {
    let display = |id: ItemId| -> String {
        meta.get(id.0 as usize)
            .map(|m| m.display_name.to_lowercase())
            .unwrap_or_else(|| reg.get(id).name.to_lowercase())
    };
    let pack = |id: ItemId| -> String {
        meta.get(id.0 as usize)
            .map(|m| m.pack.to_lowercase())
            .unwrap_or_else(|| pack_of(&reg.get(id).key).to_lowercase())
    };
    match sort {
        CatalogSort::Registry => {
            let exact = query.plain_exact();
            let rank = |id: ItemId, d: &crate::ItemDef| {
                let Some(q) = exact else {
                    return crate::pinyin::NameMatch::Exact;
                };
                let disp = meta
                    .get(id.0 as usize)
                    .map_or(d.name.as_str(), |m| m.display_name.as_str());
                let a = crate::pinyin::match_name_or_key(disp, &d.key, q);
                let b = crate::pinyin::match_name(&d.name, q);
                match (a, b) {
                    (Some(x), Some(y)) => x.min(y),
                    (x, y) => x.or(y).unwrap_or(crate::pinyin::NameMatch::PinyinInitials),
                }
            };
            found.sort_by(|&a, &b| {
                let (da, db) = (reg.get(a), reg.get(b));
                (rank(a, da), da.category, &da.key).cmp(&(rank(b, db), db.category, &db.key))
            });
            if query.is_empty() && !marks.is_empty() {
                let front: Vec<ItemId> = marks
                    .iter()
                    .filter_map(|k| reg.id(k))
                    .filter(|id| found.contains(id))
                    .collect();
                found.retain(|id| !front.contains(id));
                found.splice(0..0, front);
            }
        }
        CatalogSort::Name => found
            .sort_by(|&a, &b| (display(a), &reg.get(a).key).cmp(&(display(b), &reg.get(b).key))),
        CatalogSort::Pack => found.sort_by(|&a, &b| {
            (pack(a), display(a), &reg.get(a).key).cmp(&(pack(b), display(b), &reg.get(b).key))
        }),
        CatalogSort::CraftableFirst => found.sort_by(|&a, &b| {
            let (da, db) = (reg.get(a), reg.get(b));
            (cache.craft_rank(a), da.category, &da.key).cmp(&(
                cache.craft_rank(b),
                db.category,
                &db.key,
            ))
        }),
    }
}
