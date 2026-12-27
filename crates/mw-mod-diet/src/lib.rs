//! 饮食、营养均衡、菜品多样性与本地厨房协同接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-diet`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 领域契约 [`DietDomain`]（基础 `PlayerDiet`，无厨房菜品，意图 [`Intent`]、暂存差量 [`DietStage`]、只读视图 [`DietRead`]）；
//! 托管饥饿与四类营养衰减、进食增益与多样性阶梯、本地厨房规划扣料、`MealEaten`/`DishCooked` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod book;
mod codec;
mod meals;
pub use book::{
    cookware_provides, garden_dish_ids, is_garden_dish, is_later_dish, later_dish_ids,
    verify_garden_ingredients, verify_later_menu, DietMilestone, RecipeBookProgress,
    EXTRA_COOKWARE, MIN_FEAST_DISHES,
};
use mw_diet::menu::menu;
pub use mw_diet::{is_splash, SPLASH_RADIUS};
mod kitchen_site;
mod kitchen_station;
pub use kitchen_site::{KitchenSite, KitchenSitesModule};
pub use kitchen_station::{
    cookware, kind_of, parts, prep_inputs, KitchenSnapshot, KitchenView, KITCHEN_SITES_ID, PREPS,
    STOVE_BLOCK,
};
pub use mw_diet::preserved_index;
mod player;
mod player_potion;
pub use player::{category, level_key, level_of, Nutrition, PlayerDiet};
mod commands;
mod domain;
mod intent;
mod legacy;
mod model;
mod stage;
mod system;
mod view;

use mw_runtime::{BuildError, Builder, Module};

pub use model::{DietSnapshot, DishCooked, MealEaten, PlayerDietView};
pub use mw_diet::{
    default_saturation_milli, Activity, Buffs, Category, DietRules, ExhaustionRates, HungerStatus,
    Intensity, RegenMode, Ward, ZeroEffect, EXHAUSTION_STEP, INITIAL_SATURATION, MAX_FOOD,
    MAX_SATURATION, MILLI,
};
pub use system::DietSystem;

pub use domain::{scope, DietDomain};
pub use intent::{Act, Intent, Op, Plan};
pub use legacy::import_legacy;
pub use stage::{commit, DietStage};
pub use view::{DietRead, Diets, FoodInfo, Limits};

/// 饮食与厨房模块共用的稳定标识。
pub const DIET_ID: &str = "base:diet";

/// 将玩家饮食营养、进食多样化与厨房烹调系统接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct DietModule;

impl Module for DietModule {
    fn id(&self) -> &'static str {
        DIET_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.registry().kind("item");
        b.registry().ids("item", menu().keys().cloned())?;
        b.system(DietSystem::empty())
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "diet",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["diet"],
    domains: &[DIET_ID],
};
