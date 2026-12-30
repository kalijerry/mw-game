//! 熔炉段：四个槽（两输入、燃料、输出）加燃烧状态。熔炉与箱子共用同一张坐标表，
//! 区别只在 [`crate::Chest::burn`] 是否有值；转移规则见 [`admit`]。
//!
//! 域只管槽位与燃烧状态的存取、核对和存档，不推进燃烧：推进仍由宿主的模拟步完成。

use crate::{Dir, FurnaceKind};
use mw_items::{ItemId, ItemRegistry, RecipeRegistry};
use mw_runtime::action::{Reject, ResKey};
use std::collections::BTreeSet;

/// 输入槽个数。
pub const FURNACE_INPUTS: usize = 2;
/// 燃料槽序号。
pub const FURNACE_FUEL_SLOT: u32 = 2;
/// 输出槽序号。
pub const FURNACE_OUTPUT_SLOT: u32 = 3;
/// 熔炉总格数。
pub const FURNACE_SLOTS: usize = 4;

/// 熔炉的燃烧状态，毫秒均取游戏时间。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Burn {
    /// 当前这份燃料剩余的燃烧时间。
    pub fuel_left_ms: u64,
    /// 当前这份燃料的初始时长，供量表显示。
    pub fuel_max_ms: u64,
    /// 当前熔炼进度。
    pub progress_ms: u64,
    /// 当前熔炼总耗时。
    pub duration_ms: u64,
    /// 正在熔炼的配方标识，空表示空闲。
    pub recipe: Option<String>,
}

/// 默认燃料燃烧时长表（毫秒），物品名不在表里就不是燃料。
pub fn fuel_burn_ms(key: &str) -> Option<u64> {
    match key {
        "coal" => Some(32_000),
        "charcoal" => Some(24_000),
        "log" | "log_birch" | "log_pine" | "log_redwood" | "log_steam" | "log_nut"
        | "log_citrus" | "log_maple" | "log_giant" | "log_fruit" | "log_frost" | "log_palm"
        | "log_resin" => Some(12_000),
        "plank" => Some(6_000),
        "stick" => Some(2_000),
        _ => None,
    }
}

/// 只能当燃料的物品：是燃料，又没有哪条熔炉配方拿它当料。原料槽不收这种物品。
pub fn is_fuel_only(key: &str, item: ItemId, recipes: &RecipeRegistry) -> bool {
    fuel_burn_ms(key).is_some()
        && !recipes
            .at_station("furnace")
            .any(|r| r.ingredients().iter().any(|s| s.item == item))
}

/// 按配方表算出全部只能当燃料的物品名，交给 [`crate::Containers::set_fuel_only`]。
pub fn fuel_only_items(items: &ItemRegistry, recipes: &RecipeRegistry) -> BTreeSet<String> {
    items
        .ids()
        .filter(|&id| is_fuel_only(&items.get(id).key, id, recipes))
        .map(|id| items.get(id).key.clone())
        .collect()
}

fn is_input(slot: u32) -> bool {
    slot < FURNACE_FUEL_SLOT
}

/// 熔炉槽位的放入规则：输出槽只出不进，燃料槽只收燃料，输入槽拒收只能当燃料的物品，
/// 专用炉具额外拒绝不符合 [`FurnaceKind`] 分类的原料。取出不受限。
pub(crate) fn admit(
    slot: u32,
    dir: Dir,
    key: &ResKey,
    fuel_only: bool,
    kind: FurnaceKind,
) -> Result<(), Reject> {
    if dir == Dir::ToPlayer {
        return Ok(());
    }
    match slot {
        FURNACE_OUTPUT_SLOT => Err(Reject::Invalid("输出槽不接收放入")),
        FURNACE_FUEL_SLOT if fuel_burn_ms(&key.item).is_none() => {
            Err(Reject::Invalid("该物品不是燃料"))
        }
        s if is_input(s) && fuel_only => Err(Reject::Invalid("该物品只能当燃料")),
        s if is_input(s) && !kind.accepts_input(&key.item) => {
            Err(Reject::Invalid(kind.reject_input_reason()))
        }
        _ => Ok(()),
    }
}

/// 光标点选（`Swap`）的放入规则：槽里换成 `to`。输出槽只能减少同种物品，燃料槽只收燃料，
/// 输入槽里只能当燃料或不符合 [`FurnaceKind`] 分类的物品也只能减少。
pub(crate) fn admit_swap(
    slot: u32,
    from: &Option<(ResKey, u32)>,
    to: &Option<(ResKey, u32)>,
    fuel_only: bool,
    kind: FurnaceKind,
) -> Result<(), Reject> {
    let Some((key, n)) = to else {
        return Ok(());
    };
    let shrinks = matches!(from, Some((have, left)) if have == key && n <= left);
    match slot {
        FURNACE_OUTPUT_SLOT if !shrinks => Err(Reject::Invalid("输出槽不接收放入")),
        FURNACE_FUEL_SLOT if fuel_burn_ms(&key.item).is_none() => {
            Err(Reject::Invalid("该物品不是燃料"))
        }
        s if is_input(s) && fuel_only && !shrinks => Err(Reject::Invalid("该物品只能当燃料")),
        s if is_input(s) && !shrinks && !kind.accepts_input(&key.item) => {
            Err(Reject::Invalid(kind.reject_input_reason()))
        }
        _ => Ok(()),
    }
}
