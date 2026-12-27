//! 库网终端合成与连锁合成的纯确定性规划器（单机与联机权威端共用）。
//!
//! 优先消耗同批次中间产物，其次从库网取料，可选从玩家背包/行囊/副手补齐，
//! 并在落盘前通过槽位级 `SpacePreflight` 校验确保单事务严格守恒。

use std::collections::BTreeMap;

use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

/// 单步终端合成允许的最大批次数。
pub const MAX_CRAFT_BATCHES: u32 = 4096;
/// 单次终端连锁合成允许的最大拓扑步骤数。
pub const MAX_CHAIN_STEPS: usize = 64;
/// 单次终端连锁合成允许的最大累计执行次数。
pub const MAX_TOTAL_RUNS: u32 = 4096;

/// 终端合成行为开关。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VaultCraftConfig {
    /// 库网余量不足时，是否允许从玩家背包、行囊与副手补足原料。
    pub pull_player: bool,
    /// 玩家背包与行囊放不下时，是否允许将剩余成品回写至库网（默认否，严格空间预检）。
    pub overflow_to_vault: bool,
}

/// 终端合成规划失败原因（失败时不应对任何实时状态做改动）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultCraftError {
    /// 步骤列表为空或批次数为 0。
    EmptySteps,
    /// 步骤数超出 [`MAX_CHAIN_STEPS`]。
    TooManySteps,
    /// 累计执行次数超出 [`MAX_TOTAL_RUNS`]。
    TooManyRuns,
    /// 配方标识不存在。
    UnknownRecipe(String),
    /// 配方不是 2×2/3×3 合成格配方。
    UnsupportedStation(String),
    /// 配料里有合成手具（物品稳定键）：终端合成会把配料扣光，所以不代做。
    GridTool(String),
    /// 联合料池原料不足。
    MissingMaterial {
        /// 缺少的物品稳定键。
        item_key: String,
        /// 所需总量。
        need: u64,
        /// 可用总量。
        have: u64,
    },
    /// 玩家背包与行囊空位不足以接收全部净产出。
    InsufficientSpace {
        /// 放不下的成品稳定键。
        item_key: String,
        /// 缺少容量的件数。
        short: u32,
    },
}

/// 单事务终端合成的精确差量计划，键按字典序稳定排列。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VaultCraftPlan {
    /// 需从库网扣除的物品与件数。
    pub vault_take: BTreeMap<String, u32>,
    /// 需从玩家主背包/快捷栏/行囊扣除的物品与件数（对应 `Op::Take`）。
    pub player_take: BTreeMap<String, u32>,
    /// 需从玩家副手扣除的物品与件数（对应 `Op::TakeOff`）。
    pub player_take_off: BTreeMap<String, u32>,
    /// 需发放到玩家背包/行囊的净产出与余料（对应 `Op::Give`）。
    pub player_give: BTreeMap<String, u32>,
    /// 配置允许回写时需存回库网的溢出成品。
    pub vault_put: BTreeMap<String, u32>,
    /// 累计执行的合成次数。
    pub total_runs: u32,
}

/// 从后往前扣除无附加数据的同种物品（与 `mw_mod_player::ops::take_kind` 完全一致）。
fn take_plain_back(inv: &mut Inventory, item: ItemId, mut n: u32) -> u32 {
    for i in (0..inv.len()).rev() {
        if n == 0 {
            break;
        }
        if inv
            .get(i)
            .is_some_and(|s| s.item == item && s.data.is_none())
        {
            n -= inv.take_from(i, n).map_or(0, |s| s.count);
        }
    }
    n
}

fn add_u32(map: &mut BTreeMap<String, u32>, key: &str, count: u32) -> Result<(), VaultCraftError> {
    if count == 0 {
        return Ok(());
    }
    let entry = map.entry(key.to_owned()).or_insert(0);
    *entry = entry
        .checked_add(count)
        .ok_or(VaultCraftError::TooManyRuns)?;
    Ok(())
}

/// 纯确定性规划一次终端单步或连锁合成，校验料池与空间预检，不修改任何实时状态。
pub fn plan_vault_craft(
    steps: &[(String, u32)],
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    vault_stock: &BTreeMap<String, u64>,
    player: &PlayerInv,
    cfg: VaultCraftConfig,
) -> Result<VaultCraftPlan, VaultCraftError> {
    if steps.is_empty() {
        return Err(VaultCraftError::EmptySteps);
    }
    if steps.len() > MAX_CHAIN_STEPS {
        return Err(VaultCraftError::TooManySteps);
    }
    let mut rem_vault = vault_stock.clone();
    let mut trial = player.clone();
    let mut produced: BTreeMap<String, u32> = BTreeMap::new();
    let mut plan = VaultCraftPlan::default();

    for (rid, batches) in steps {
        if *batches == 0 || *batches > MAX_CRAFT_BATCHES {
            return Err(VaultCraftError::EmptySteps);
        }
        plan.total_runs = plan
            .total_runs
            .checked_add(*batches)
            .filter(|&t| t <= MAX_TOTAL_RUNS)
            .ok_or(VaultCraftError::TooManyRuns)?;
        let recipe = recipes
            .get(rid)
            .ok_or_else(|| VaultCraftError::UnknownRecipe(rid.clone()))?;
        if !recipe.is_grid() || (recipe.station != "hand" && recipe.station != "workbench") {
            return Err(VaultCraftError::UnsupportedStation(recipe.station.clone()));
        }
        if let Some(tool) = recipe
            .ingredients()
            .iter()
            .find(|s| items.is_grid_tool(s.item))
        {
            return Err(VaultCraftError::GridTool(items.get(tool.item).key.clone()));
        }
        for ing in recipe.ingredients() {
            let need = ing
                .count
                .checked_mul(*batches)
                .ok_or(VaultCraftError::TooManyRuns)?;
            let key = items.get(ing.item).key.as_str();
            let mut left = need;
            if let Some(pool_have) = produced.get_mut(key) {
                let take = (*pool_have).min(left);
                *pool_have -= take;
                left -= take;
                if *pool_have == 0 {
                    produced.remove(key);
                }
            }
            if left > 0 {
                if let Some(v_have) = rem_vault.get_mut(key) {
                    let take = (*v_have).min(u64::from(left)) as u32;
                    *v_have -= u64::from(take);
                    left -= take;
                    add_u32(&mut plan.vault_take, key, take)?;
                }
            }
            if left > 0 && cfg.pull_player {
                let after_inv = take_plain_back(&mut trial.inv, ing.item, left);
                let after_pack = take_plain_back(&mut trial.pack, ing.item, after_inv);
                add_u32(&mut plan.player_take, key, left - after_pack)?;
                left = after_pack;
                if left > 0 {
                    let after_off = take_plain_back(&mut trial.off, ing.item, left);
                    add_u32(&mut plan.player_take_off, key, left - after_off)?;
                    left = after_off;
                }
            }
            if left > 0 {
                return Err(VaultCraftError::MissingMaterial {
                    item_key: key.to_owned(),
                    need: u64::from(need),
                    have: u64::from(need - left),
                });
            }
        }
        let out_key = items.get(recipe.output.item).key.clone();
        let made = recipe
            .output
            .count
            .checked_mul(*batches)
            .ok_or(VaultCraftError::TooManyRuns)?;
        add_u32(&mut produced, &out_key, made)?;
    }

    for (key, count) in produced {
        if count == 0 {
            continue;
        }
        let id = items
            .id(&key)
            .ok_or_else(|| VaultCraftError::UnknownRecipe(key.clone()))?;
        match trial.give(items, ItemStack::new(id, count)) {
            None => add_u32(&mut plan.player_give, &key, count)?,
            Some(rest) if cfg.overflow_to_vault => {
                add_u32(&mut plan.player_give, &key, count - rest.count)?;
                add_u32(&mut plan.vault_put, &key, rest.count)?;
            }
            Some(rest) => {
                return Err(VaultCraftError::InsufficientSpace {
                    item_key: key,
                    short: rest.count,
                });
            }
        }
    }
    Ok(plan)
}

/// 二分求解单条配方在联合料池与背包空位双重约束下的最大安全批次数。
pub fn max_vault_craft_batches(
    recipe_id: &str,
    max_cap: u32,
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    vault_stock: &BTreeMap<String, u64>,
    player: &PlayerInv,
    cfg: VaultCraftConfig,
) -> u32 {
    let mut lo = 0u32;
    let mut hi = max_cap.min(MAX_CRAFT_BATCHES);
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        let step = [(recipe_id.to_owned(), mid)];
        if plan_vault_craft(&step, items, recipes, vault_stock, player, cfg).is_ok() {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// 将已校验的 [`VaultCraftPlan`] 的玩家背包侧差量原子应用到 `player`（单机与服务端完全同构）。
pub fn apply_player_craft_plan(
    plan: &VaultCraftPlan,
    items: &ItemRegistry,
    player: &mut PlayerInv,
) -> Result<(), VaultCraftError> {
    let mut trial = player.clone();
    for (key, &count) in &plan.player_take {
        let id = items
            .id(key)
            .ok_or_else(|| VaultCraftError::UnknownRecipe(key.clone()))?;
        let left_pack = take_plain_back(
            &mut trial.pack,
            id,
            take_plain_back(&mut trial.inv, id, count),
        );
        if left_pack > 0 {
            return Err(VaultCraftError::MissingMaterial {
                item_key: key.clone(),
                need: u64::from(count),
                have: u64::from(count - left_pack),
            });
        }
    }
    for (key, &count) in &plan.player_take_off {
        let id = items
            .id(key)
            .ok_or_else(|| VaultCraftError::UnknownRecipe(key.clone()))?;
        let left_off = take_plain_back(&mut trial.off, id, count);
        if left_off > 0 {
            return Err(VaultCraftError::MissingMaterial {
                item_key: key.clone(),
                need: u64::from(count),
                have: u64::from(count - left_off),
            });
        }
    }
    for (key, &count) in &plan.player_give {
        let id = items
            .id(key)
            .ok_or_else(|| VaultCraftError::UnknownRecipe(key.clone()))?;
        if let Some(rest) = trial.give(items, ItemStack::new(id, count)) {
            return Err(VaultCraftError::InsufficientSpace {
                item_key: key.clone(),
                short: rest.count,
            });
        }
    }
    *player = trial;
    Ok(())
}
