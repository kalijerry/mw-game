//! 生存挖掘时工具铭刻改动的掉落与磨损。服务端在结算挖掘时套用。

use super::{greed_xp_bonus, ore_fortune_bonus, smelt_output, tool_wear_for_break};
use crate::base::pickup::room_for;
use crate::base::tools::held_mining_tool;
use crate::base::BaseViews;
use crate::BREAK_NO_DROP;
use mw_enchant::{has_synergy, SynergyId, ToolEnchantMod, ToolRuntimeState, GREED_EXHAUST_COST};
use mw_items::enchant_stats::{durability_permille, tool_enchant_state};
use mw_items::RecipeRegistry;
use mw_mod_terrain::BreakSpec;
use mw_runtime::action::ResKey;
use mw_world::{can_harvest, Coord};
use std::sync::Arc;

/// 一名玩家挖掘时跨命令保留的铭刻状态。
#[derive(Clone, Copy, Debug, Default)]
pub struct DigState {
    tool: ToolRuntimeState,
    /// 上一格结算时的游戏毫秒。范围和连锁挖掘的各格同拍到达，算一次动作。
    last_ms: Option<u64>,
    /// 本次动作已经结算的格数。
    cells: u32,
}

/// 一格挖掘里铭刻改动的部分。
#[derive(Clone, Debug)]
pub struct DigTuning {
    /// 工具这一格要扣的耐久。
    pub(crate) wear: u32,
    silk: Option<ResKey>,
    smelt: Option<Arc<RecipeRegistry>>,
    bonus: u32,
    tool: ToolEnchantMod,
    burns: bool,
}

impl DigTuning {
    /// 过热时继续挖掘，要受一点烫伤。
    pub fn burns(&self) -> bool {
        self.burns
    }

    /// 这一格工具要扣的耐久。
    pub fn wear(&self) -> u32 {
        self.wear
    }

    /// 贪婪诅咒每次动作多耗的饱食。
    pub fn exhaustion(&self) -> u32 {
        match self.tool.greed_xp_bonus_permille {
            0 => 0,
            _ => GREED_EXHAUST_COST,
        }
    }

    /// 采掘历练套上贪婪加成后的值。
    pub fn xp(&self, base: u64) -> u64 {
        greed_xp_bonus(base, &self.tool)
    }

    /// “熔核直收”：这一格冶炼出的成品放得下时直接进背包，返回它。
    pub(crate) fn pocketed(
        &self,
        views: &BaseViews<'_>,
        player: u64,
        spec: &BreakSpec,
        face: u8,
    ) -> Option<ResKey> {
        let direct = has_synergy(&self.tool.synergies, SynergyId::MoltenMagnet);
        if !direct || views.creative(player) || face == BREAK_NO_DROP {
            return None;
        }
        if mw_sandbox::mapping::is_no_drop(&spec.name) || !harvests(views, player, spec) {
            return None;
        }
        let (first, _) = spec.drops.iter().find(|(_, n)| *n > 0)?;
        let reg = views.player.registry();
        let out = ResKey::plain(smelt_output(self.smelt.as_ref()?, reg, first)?);
        (room_for(views, player, &out) > 0).then_some(out)
    }

    /// 精准塑形命中且工具够得上采集时，只掉原方块。
    pub(crate) fn silk(
        &self,
        views: &BaseViews<'_>,
        player: u64,
        spec: &BreakSpec,
    ) -> Option<Vec<(ResKey, u32)>> {
        let block = self.silk.clone()?;
        harvests(views, player, spec).then(|| vec![(block, 1)])
    }

    /// 在基础规则算出的掉落上套自动冶炼或时运。
    pub(crate) fn apply(
        &self,
        views: &BaseViews<'_>,
        player: u64,
        spec: &BreakSpec,
        mut base: Vec<(ResKey, u32)>,
    ) -> Vec<(ResKey, u32)> {
        if !harvests(views, player, spec) {
            return base;
        }
        let Some((first, count)) = base.first_mut() else {
            return base;
        };
        if let Some(recipes) = &self.smelt {
            if let Some(out) = smelt_output(recipes, views.player.registry(), &first.item) {
                return vec![(ResKey::plain(out), 1)];
            }
        }
        *count += self.bonus;
        base
    }
}

fn harvests(views: &BaseViews<'_>, player: u64, spec: &BreakSpec) -> bool {
    can_harvest(spec.harvest_req(), held_mining_tool(views, player))
}

/// 挖掘所在世界的固定量。
#[derive(Clone, Debug)]
pub struct DigWorld {
    /// 世界种子，时运与耐久的确定性判定用。
    pub seed: u64,
    /// 游戏毫秒。
    pub now_ms: u64,
    /// 熔炉配方，自动冶炼查表。
    pub recipes: Arc<RecipeRegistry>,
}

/// 按主手工具的铭刻结算一格；没有生效的铭刻返回 `None`。
///
/// `state` 只在挖掘确实生效后才应保存。
pub fn plan_dig(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    world: &DigWorld,
    state: &mut DigState,
) -> Option<DigTuning> {
    if views.creative(player) {
        return None;
    }
    let reg = views.player.registry();
    let stack = views.held(player)?;
    reg.get(stack.item).tool?;
    let (tool, unstable, active, data) =
        tool_enchant_state(reg, stack, state.tool.unstable_suspended);
    // 不稳定诅咒：耐久掉到两成以下停用，修回一半才恢复。
    state
        .tool
        .update_unstable(durability_permille(reg, stack), unstable);
    if !active {
        return None;
    }
    let block = views.terrain.block(pos)?;
    let name = views.terrain.break_spec(block)?.name;
    let first = state.last_ms != Some(world.now_ms);
    state.last_ms = Some(world.now_ms);
    state.cells = if first {
        1
    } else {
        state.cells.saturating_add(1)
    };
    let mend = first && state.tool.record_dig_mend(tool.dig_mend_interval);
    let molten_free = first
        && has_synergy(&tool.synergies, SynergyId::MoltenMagnet)
        && state.tool.molten_magnet_skips_wear();
    // 匠作节拍：一次动作挖多格时整次只磨两点。
    let capped = state.cells > 2 && has_synergy(&tool.synergies, SynergyId::ArtisanBeat);
    let cur = reg.tool_wear(stack);
    let mut wear = match capped {
        true => 0,
        false => tool_wear_for_break(&tool, data.as_ref(), 1, world.seed, cur, molten_free),
    };
    if mend {
        wear = wear.saturating_sub(1);
    }
    let burns = first && tool.overheat_curse && {
        let wet = in_water(views, player);
        state.tool.record_overheat_mine(world.now_ms, wet).1
    };
    let silk = (tool.silk_shape && super::is_silk_target(&name))
        .then(|| mw_sandbox::mapping::item_for_block(reg, &name))
        .flatten()
        .map(ResKey::plain);
    Some(DigTuning {
        wear,
        silk,
        smelt: tool.auto_smelt.then(|| world.recipes.clone()),
        bonus: ore_fortune_bonus(world.seed, pos, &name, data.as_ref()),
        tool,
        burns,
    })
}

/// 脚下那一格是水。
fn in_water(views: &BaseViews<'_>, player: u64) -> bool {
    let Some(feet) = views.feet(player) else {
        return false;
    };
    let cell = feet.map(|v| v.floor() as Coord);
    let block = views.terrain.block(cell);
    block
        .and_then(|b| views.terrain.break_spec(b))
        .is_some_and(|s| s.name.starts_with("base:water"))
}
