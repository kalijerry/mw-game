//! 后期菜肴图鉴、食材衔接核对、扩展炊具工序与饮食里程碑统计。
//!
//! 对接 `mw_diet::bio_cls_dish_later_1..3`（经 `menu_later` 合入 `menu()`）与
//! `mw_diet::bio_garden_and_dishes_1..4` 的配方及食材表。

use crate::DietSnapshot;
use mw_diet::menu::menu;
use mw_diet::{bio_cls_dish_later_1, bio_cls_dish_later_2, bio_cls_dish_later_3};
use mw_diet::{
    bio_garden_and_dishes_1, bio_garden_and_dishes_2, bio_garden_and_dishes_3,
    bio_garden_and_dishes_4, PROVIDES,
};
use std::collections::{BTreeMap, BTreeSet};

/// 多样性宴席烹饪达标所需的最少不同菜肴种数。
pub const MIN_FEAST_DISHES: usize = 4;

/// 后期菜肴新增的手工炊具与工序（蒸笼提供“蒸”，冰盒提供“冻”）。
pub const EXTRA_COOKWARE: &[(&str, &[&str])] = bio_cls_dish_later_1::EXTRA_PROVIDES;

/// 查询某件炊具（支持带或不带 `base:` 前缀）可提供的工序列表，覆盖基础表与后期扩展表。
pub fn cookware_provides(id: &str) -> Option<&'static [&'static str]> {
    let bare = id.strip_prefix("base:").unwrap_or(id);
    PROVIDES
        .iter()
        .chain(EXTRA_COOKWARE.iter())
        .find(|(k, _)| k.strip_prefix("base:").unwrap_or(k) == bare)
        .map(|(_, ps)| *ps)
}

/// 全部后期菜肴（`bio_cls_dish_later_1..3`）的登记标识。
pub fn later_dish_ids() -> Vec<&'static str> {
    bio_cls_dish_later_1::RECIPES
        .iter()
        .map(|r| r.id)
        .chain(bio_cls_dish_later_2::RECIPES.iter().map(|r| r.id))
        .chain(bio_cls_dish_later_3::RECIPES.iter().map(|r| r.id))
        .collect()
}

/// 全部园艺菜肴（`bio_garden_and_dishes_2..4`）的登记标识。
pub fn garden_dish_ids() -> Vec<&'static str> {
    bio_garden_and_dishes_2::RECIPES
        .iter()
        .map(|r| r.id)
        .chain(bio_garden_and_dishes_3::RECIPES.iter().map(|r| r.id))
        .chain(bio_garden_and_dishes_4::RECIPES.iter().map(|r| r.id))
        .collect()
}

/// 是否为后期菜肴（`bio_cls_dish_later_1..3`）。
pub fn is_later_dish(id: &str) -> bool {
    let full = if id.starts_with("base:") {
        std::borrow::Cow::Borrowed(id)
    } else {
        std::borrow::Cow::Owned(format!("base:{id}"))
    };
    static SET: std::sync::OnceLock<BTreeSet<&'static str>> = std::sync::OnceLock::new();
    SET.get_or_init(|| later_dish_ids().into_iter().collect())
        .contains(full.as_ref())
}

/// 是否为园艺前期菜肴（`bio_garden_and_dishes_2..4`）。
pub fn is_garden_dish(id: &str) -> bool {
    let full = if id.starts_with("base:") {
        std::borrow::Cow::Borrowed(id)
    } else {
        std::borrow::Cow::Owned(format!("base:{id}"))
    };
    static SET: std::sync::OnceLock<BTreeSet<&'static str>> = std::sync::OnceLock::new();
    SET.get_or_init(|| garden_dish_ids().into_iter().collect())
        .contains(full.as_ref())
}

/// 核对全部 85 道后期菜肴是否已正确并入运行时 `menu()`（含工序与配料数一致）。
pub fn verify_later_menu() -> Result<(), Vec<String>> {
    let m = menu();
    let mut errs = Vec::new();
    macro_rules! check_group {
        ($mod:ident) => {
            for r in $mod::RECIPES {
                match m.get(r.id) {
                    None => errs.push(format!("missing later dish {}", r.id)),
                    Some((_, need)) => {
                        let expected_items: Vec<(String, u32)> = r
                            .parts
                            .iter()
                            .map(|&(id, n)| (id.to_owned(), u32::from(n)))
                            .collect();
                        if need.items != expected_items {
                            errs.push(format!("item mismatch for {}", r.id));
                        }
                        let expected_procs: Vec<String> =
                            r.processes.iter().map(|p| (*p).to_owned()).collect();
                        if need.processes != expected_procs {
                            errs.push(format!("process mismatch for {}", r.id));
                        }
                    }
                }
            }
        };
    }
    check_group!(bio_cls_dish_later_1);
    check_group!(bio_cls_dish_later_2);
    check_group!(bio_cls_dish_later_3);
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs)
    }
}

/// 核对 `bio_garden_and_dishes_1..4` 的菜肴与食材在运行时 `menu()` 中的衔接一致性。
pub fn verify_garden_ingredients() -> Result<(), Vec<String>> {
    let m = menu();
    let mut errs = Vec::new();
    let mut known_ing = BTreeSet::new();
    for &(id, ..) in bio_garden_and_dishes_1::INGREDIENTS {
        known_ing.insert(id);
    }
    for &(id, ..) in bio_garden_and_dishes_2::INGREDIENTS {
        known_ing.insert(id);
    }
    for &(id, ..) in bio_garden_and_dishes_3::INGREDIENTS {
        known_ing.insert(id);
    }
    for &(id, ..) in bio_garden_and_dishes_4::INGREDIENTS {
        known_ing.insert(id);
    }
    for id in garden_dish_ids() {
        match m.get(id) {
            None => errs.push(format!("missing garden dish {id}")),
            Some((_, need)) => {
                for (item, _) in &need.items {
                    if !known_ing.contains(item.as_str()) {
                        errs.push(format!("unregistered garden ingredient {item} in {id}"));
                    }
                }
            }
        }
    }
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs)
    }
}

/// 菜谱收集与烹饪进度统计。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeBookProgress {
    /// 菜单总菜品数。
    pub total_dishes: usize,
    /// 后期菜肴总数。
    pub later_total: usize,
    /// 园艺菜肴总数。
    pub garden_total: usize,
    /// 已烹调过的不同菜肴数。
    pub cooked_distinct: usize,
    /// 已烹调过的不同后期菜肴数。
    pub cooked_later_distinct: usize,
    /// 已进食过的不同菜肴数。
    pub eaten_distinct: usize,
    /// 已烹调菜肴标识集合。
    pub cooked_dishes: BTreeSet<String>,
    /// 各菜肴累计进食次数。
    pub eaten_counts: BTreeMap<String, u32>,
}

impl Default for RecipeBookProgress {
    fn default() -> Self {
        Self {
            total_dishes: menu().len(),
            later_total: later_dish_ids().len(),
            garden_total: garden_dish_ids().len(),
            cooked_distinct: 0,
            cooked_later_distinct: 0,
            eaten_distinct: 0,
            cooked_dishes: BTreeSet::new(),
            eaten_counts: BTreeMap::new(),
        }
    }
}

impl RecipeBookProgress {
    /// 由已烹调集合与进食计数构建只读统计视图。
    pub fn from_records(
        cooked_dishes: BTreeSet<String>,
        eaten_counts: BTreeMap<String, u32>,
    ) -> Self {
        let cooked_later_distinct = cooked_dishes.iter().filter(|id| is_later_dish(id)).count();
        let cooked_distinct = cooked_dishes.len();
        let eaten_distinct = eaten_counts.len();
        Self {
            total_dishes: menu().len(),
            later_total: later_dish_ids().len(),
            garden_total: garden_dish_ids().len(),
            cooked_distinct,
            cooked_later_distinct,
            eaten_distinct,
            cooked_dishes,
            eaten_counts,
        }
    }
}

/// 饮食与烹饪侧对农牧生态通关里程碑的只读贡献。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DietMilestone {
    /// 已烹调不同菜肴数。
    pub cooked_distinct: usize,
    /// 已烹调不同后期菜肴数。
    pub cooked_later_distinct: usize,
    /// 当前玩家中达到的最高饮食多样性档位（`0..=3`）。
    pub max_variety_tier: u8,
    /// 是否存在四类营养均达到平衡阈值（≥ 50）的玩家。
    pub nutrients_balanced: bool,
    /// 是否达成多样性宴席烹饪目标（≥ [`MIN_FEAST_DISHES`] 种且含后期菜肴）。
    pub feast_ready: bool,
}

impl DietSnapshot {
    /// 导出饮食与烹饪侧的只读里程碑状态。
    pub fn milestone(&self) -> DietMilestone {
        let max_variety_tier = self
            .players
            .iter()
            .map(|p| p.variety_tier)
            .max()
            .unwrap_or(0);
        let nutrients_balanced = self
            .players
            .iter()
            .any(|p| p.nutrients.iter().all(|&v| v >= 50));
        DietMilestone {
            cooked_distinct: self.recipe_book.cooked_distinct,
            cooked_later_distinct: self.recipe_book.cooked_later_distinct,
            max_variety_tier,
            nutrients_balanced,
            feast_ready: self.recipe_book.cooked_distinct >= MIN_FEAST_DISHES
                && self.recipe_book.cooked_later_distinct >= 1,
        }
    }
}
