//! 配方用途反查与按时代（设备等级）、工位、流体/副产条件筛选。

use super::catalog::{PlannerCatalog, PlannerRecipe};

/// 配方查询筛选条件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecipeFilter {
    /// 仅保留来源时代/设备等级不低于此值的配方。
    pub min_tier: Option<u8>,
    /// 仅保留来源时代/设备等级不高于此值的配方。
    pub max_tier: Option<u8>,
    /// 仅保留指定配方站的配方。
    pub station: Option<String>,
    /// `Some(true)` 仅含流体配方；`Some(false)` 仅非流体配方。
    pub has_fluid: Option<bool>,
    /// `Some(true)` 仅含副产配方；`Some(false)` 仅无副产配方。
    pub has_byproduct: Option<bool>,
}

impl RecipeFilter {
    /// 判断单条配方是否满足全部筛选条件。
    pub fn matches(&self, recipe: &PlannerRecipe) -> bool {
        if let Some(min) = self.min_tier {
            if recipe.min_tier < min {
                return false;
            }
        }
        if let Some(max) = self.max_tier {
            if recipe.min_tier > max {
                return false;
            }
        }
        if let Some(st) = &self.station {
            if recipe.station != *st {
                return false;
            }
        }
        if let Some(want_fluid) = self.has_fluid {
            if recipe.has_fluid() != want_fluid {
                return false;
            }
        }
        if let Some(want_bp) = self.has_byproduct {
            if recipe.has_byproduct() != want_bp {
                return false;
            }
        }
        true
    }
}

/// 按条件筛选目录中的全部配方。
pub fn filter_recipes<'a>(
    catalog: &'a PlannerCatalog,
    filter: &RecipeFilter,
) -> Vec<&'a PlannerRecipe> {
    catalog.all().iter().filter(|r| filter.matches(r)).collect()
}

/// 反查以指定资源为输入的配方，并叠加筛选条件。
pub fn recipes_using_item<'a>(
    catalog: &'a PlannerCatalog,
    pool_key: &str,
    filter: &RecipeFilter,
) -> Vec<&'a PlannerRecipe> {
    catalog
        .uses_of(pool_key)
        .into_iter()
        .filter(|r| filter.matches(r))
        .collect()
}
