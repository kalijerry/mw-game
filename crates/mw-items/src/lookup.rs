use std::collections::BTreeMap;

use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::recipe::{Recipe, RecipeRegistry};

/// 一条配方对玩家当前背包而言还差什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Availability {
    /// 材料是否齐全，齐全即可制作。
    pub craftable: bool,
    /// 仍缺的物品与件数，已够的不列出。
    pub missing: Vec<ItemStack>,
}

/// 缺料判断眼里的“手头有多少”：单个背包，或调用方汇总好的多处库存。
pub trait Stock {
    /// 这件物品现有多少个。
    fn amount(&self, item: ItemId) -> u32;
}

impl Stock for Inventory {
    fn amount(&self, item: ItemId) -> u32 {
        self.count(item)
    }
}

impl Stock for BTreeMap<ItemId, u32> {
    fn amount(&self, item: ItemId) -> u32 {
        self.get(&item).copied().unwrap_or(0)
    }
}

/// 对照现有库存计算配方的缺料；材料齐全时 craftable 为真。
pub fn availability(recipe: &Recipe, inv: &dyn Stock) -> Availability {
    let missing: Vec<ItemStack> = recipe
        .ingredients()
        .into_iter()
        .filter_map(|need| {
            let have = inv.amount(need.item);
            (have < need.count).then(|| ItemStack::new(need.item, need.count - have))
        })
        .collect();
    Availability {
        craftable: missing.is_empty(),
        missing,
    }
}

fn match_aliases(aliases: &[String], q: &str) -> Option<crate::pinyin::NameMatch> {
    aliases
        .iter()
        .filter_map(|alias| {
            crate::pinyin::match_name(alias, q).map(|m| m.max(crate::pinyin::NameMatch::Literal))
        })
        .min()
}

fn best_match(
    a: Option<crate::pinyin::NameMatch>,
    b: Option<crate::pinyin::NameMatch>,
) -> Option<crate::pinyin::NameMatch> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, y) => x.or(y),
    }
}

/// 按名称（含拼音全拼与首字母）、搜索别名或标识搜索，忽略大小写。
/// 排序优先顺序：完全匹配 > 字面子串 > 拼音全拼 > 拼音首字母，再按类别、标识排序。空查询返回全部。
pub fn search(reg: &ItemRegistry, query: &str) -> Vec<ItemId> {
    let q = query.trim();
    let mut found: Vec<(crate::pinyin::NameMatch, ItemId)> = reg
        .ids()
        .filter_map(|id| {
            let d = reg.get(id);
            let rank = if q.is_empty() {
                Some(crate::pinyin::NameMatch::Exact)
            } else {
                best_match(
                    crate::pinyin::match_name_or_key(&d.name, &d.key, q),
                    match_aliases(&d.aliases, q),
                )
            };
            rank.map(|r| (r, id))
        })
        .collect();
    found.sort_by(|&(ra, a), &(rb, b)| {
        let (da, db) = (reg.get(a), reg.get(b));
        (ra, da.category, &da.key).cmp(&(rb, db.category, &db.key))
    });
    found.into_iter().map(|(_, id)| id).collect()
}

/// 按外部本地化显示名、定义名、搜索别名与标识共同搜索（均支持拼音全拼与首字母），取最高优先级排序。
pub fn search_with_names(
    reg: &ItemRegistry,
    query: &str,
    mut display_of: impl FnMut(ItemId) -> String,
) -> Vec<ItemId> {
    let q = query.trim();
    let mut found: Vec<(crate::pinyin::NameMatch, ItemId)> = reg
        .ids()
        .filter_map(|id| {
            let d = reg.get(id);
            let rank = if q.is_empty() {
                Some(crate::pinyin::NameMatch::Exact)
            } else {
                let disp = display_of(id);
                let a = crate::pinyin::match_name_or_key(&disp, &d.key, q);
                let b = crate::pinyin::match_name(&d.name, q);
                let c = match_aliases(&d.aliases, q);
                best_match(best_match(a, b), c)
            };
            rank.map(|r| (r, id))
        })
        .collect();
    found.sort_by(|&(ra, a), &(rb, b)| {
        let (da, db) = (reg.get(a), reg.get(b));
        (ra, da.category, &da.key).cmp(&(rb, db.category, &db.key))
    });
    found.into_iter().map(|(_, id)| id).collect()
}

/// “怎么做”：当前就能做的排前面，其次是缺料种类少的。
pub fn how_to_make<'a>(
    recipes: &'a RecipeRegistry,
    item: ItemId,
    inv: &dyn Stock,
) -> Vec<(&'a Recipe, Availability)> {
    let mut list: Vec<_> = recipes
        .makers(item)
        .into_iter()
        .map(|r| (r, availability(r, inv)))
        .collect();
    list.sort_by_key(|(_, a)| (!a.craftable, a.missing.len()));
    list
}

/// “能用来做什么”，排序规则相同。
pub fn used_for<'a>(
    recipes: &'a RecipeRegistry,
    item: ItemId,
    inv: &dyn Stock,
) -> Vec<(&'a Recipe, Availability)> {
    let mut list: Vec<_> = recipes
        .uses(item)
        .into_iter()
        .map(|r| (r, availability(r, inv)))
        .collect();
    list.sort_by_key(|(_, a)| (!a.craftable, a.missing.len()));
    list
}
