//! 挖掘（占好几格的整机不论挖哪一格，都按主格算）：玩家（磨损与箱内物转入；创造模式不磨损不掉落）→ 地形（可破坏、工具）→ 容器（清空）→ 掉落（生存产物一律落在方块位置，400 ms 拾取延迟）。

use crate::base::player_ops::{player_part, Book};
use crate::base::tools::{harvest_outcome, held_mining_tool, HarvestOutcome};
use crate::base::{BasePlans, BaseViews};
use crate::enchant::DigTuning;
use crate::table::{CONTAINERS, DROPS};
use crate::Part;
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent};
use mw_mod_drops::{DropsDomain, Intent as DropsIntent};
use mw_mod_player::Op;
use mw_mod_terrain::{home, BreakSpec, Intent as TerrainIntent, TerrainDomain};
use mw_runtime::action::{Domain, Ledger, Place, Reason, Reject, ResKey};
use mw_world::Coord;
use mw_world::AIR;
use std::collections::BTreeMap;
mod check_drops_ops;
pub(crate) use check_drops_ops::check_drops;

/// `Break.face` 的特殊取值：只拆除，不产出掉落、不核对采集工具（玩法包已认领的方块、工具不够的挖掘）。
pub const BREAK_NO_DROP: u8 = 6;
/// `Break.face` 的特殊取值：掉落落在方块所在格而不进背包（背包放不下整份掉落时）。
pub const BREAK_TO_GROUND: u8 = 7;

fn check_mode(face: u8) -> Result<(), Reject> {
    if face > BREAK_TO_GROUND {
        return Err(Reject::Invalid("挖掘方式无效"));
    }
    Ok(())
}

fn spec_at(views: &BaseViews<'_>, pos: [Coord; 3]) -> Result<BreakSpec, Reject> {
    let block = views.terrain.block(pos).ok_or(Reject::Missing)?;
    if block == AIR {
        return Err(Reject::Missing);
    }
    views
        .terrain
        .break_spec(block)
        .ok_or(Reject::Invalid("方块未登记"))
}

/// 容器里现有的全部物品，按物品键合并。
fn contents(views: &BaseViews<'_>, pos: [Coord; 3]) -> BTreeMap<ResKey, u32> {
    let mut all = BTreeMap::new();
    for (key, n) in views
        .containers
        .chest(pos)
        .map(|c| c.keyed())
        .unwrap_or_default()
        .into_iter()
        .flatten()
    {
        *all.entry(key).or_insert(0u32) += n;
    }
    all
}

/// 抽屉柜一格远超堆叠上限，背包多半装不下：生存拆掉时里面的东西和方块一起掉在原地。
fn spills(views: &BaseViews<'_>, player: u64, spec: &BreakSpec) -> bool {
    !views.creative(player) && mw_mod_containers::drawer_spec(&spec.name).is_some()
}

/// 固定掉落之外的那一份；开了保苗规则时，保苗格的树叶没掉出东西也补一株树苗。
fn push_bonus(views: &BaseViews<'_>, block: &str, pos: [Coord; 3], out: &mut Vec<(ResKey, u32)>) {
    let reg = views.player.registry();
    let mut bonus = mw_sandbox::mapping::bonus_drop(reg, block, pos);
    if views.terrain.sapling_floor() {
        // 果树叶这一格本来掉果子时，树苗另给。
        if let Some(sapling) = mw_sandbox::mapping::floor_sapling(reg, block, pos) {
            if bonus != Some(sapling) {
                out.extend(bonus.take().map(|b| (ResKey::plain(b), 1)));
                bonus = Some(sapling);
            }
        }
    }
    out.extend(bonus.map(|b| (ResKey::plain(b), 1)));
}

/// 生存模式下挖掘 `pos` 处方块应产出的全部物品（单机、服务端与地面掉落模式共用）。
///
/// 剪刀完整回收与普通清理互斥；创造模式、`BREAK_NO_DROP` 和显式无掉落为空（精准塑形除外）。
fn planned_drops(
    views: &BaseViews<'_>,
    player: u64,
    spec: &BreakSpec,
    pos: [Coord; 3],
    face: u8,
    dig: Option<&DigTuning>,
) -> Vec<(ResKey, u32)> {
    if views.creative(player) || face == BREAK_NO_DROP {
        return Vec::new();
    }
    if let Some(silk) = dig.and_then(|d| d.silk(views, player, spec)) {
        return silk;
    }
    if mw_sandbox::mapping::is_no_drop(&spec.name) {
        return Vec::new();
    }
    let reg = views.player.registry();
    let mut out = Vec::new();
    match mw_sandbox::mapping::drop_rule_for_block(reg, &spec.name) {
        mw_sandbox::mapping::DropRule::SpecialTool { tool, item } => {
            let qualified =
                held_mining_tool(views, player).is_some_and(|t| t.kind.serves(tool) && t.tier >= 1);
            let grafted = views
                .held(player)
                .filter(|s| reg.get(s.item).key == "tool_grafter")
                .and_then(|_| mw_sandbox::mapping::graft_sapling(reg, &spec.name));
            if qualified {
                out.push((ResKey::plain(item), 1));
            } else if let Some(sapling) = grafted {
                out.push((ResKey::plain(sapling), 1));
                if let Some(native) = mw_sandbox::mapping::graft_native(reg, pos) {
                    out.push((ResKey::plain(native), 1));
                }
            } else {
                if let Some(base) = mw_sandbox::mapping::clear_drop(reg, &spec.name) {
                    out.push((ResKey::plain(base), 1));
                }
                push_bonus(views, &spec.name, pos, &mut out);
            }
        }
        mw_sandbox::mapping::DropRule::Default(_)
        | mw_sandbox::mapping::DropRule::Override(_)
        | mw_sandbox::mapping::DropRule::None => {
            if harvest_outcome(views, player, spec, face) != HarvestOutcome::Harvest {
                return Vec::new();
            }
            for (item, count) in spec.drops.iter().filter(|(_, n)| *n > 0) {
                out.push((ResKey::plain(item.clone()), *count));
            }
            push_bonus(views, &spec.name, pos, &mut out);
        }
    }
    match dig {
        Some(dig) => dig.apply(views, player, spec, out),
        None => out,
    }
}

pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    face: u8,
    dig: Option<&DigTuning>,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    check_mode(face)?;
    let pos = home(views.terrain, pos);
    let spec = spec_at(views, pos)?;
    let reg = views.player.registry();
    let creative = views.creative(player);
    let mut ops = Vec::new();
    // 创造模式瞬间破坏：不磨损、不掉落；容器里的东西仍转入背包。
    // 生存模式方块产物一律由 `check_drops` 掉在方块位置，不直接进背包。
    if !creative
        && views
            .held(player)
            .is_some_and(|h| reg.tool_spec(h).is_some())
    {
        let amount = dig.map_or(1, |d| d.wear);
        if amount > 0 {
            ops.push((Op::WearHeld { amount }, Book::Keep));
        }
    }
    let holds = spec.container.is_some()
        || mw_mod_containers::lock_slots(&spec.name).is_some_and(|n| n > 0);
    if holds && !spills(views, player, &spec) {
        for (key, count) in contents(views, pos) {
            ops.push((Op::Give { key, count }, Book::Transfer));
        }
    }
    if let Some(key) = dig.and_then(|d| d.pocketed(views, player, &spec, face)) {
        ops.push((Op::Give { key, count: 1 }, Book::Mined));
    }
    player_part(views, player, ops, plans)
}

pub(crate) fn check_terrain(
    views: &BaseViews<'_>,
    _player: u64,
    pos: [Coord; 3],
    face: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    check_mode(face)?;
    let pos = home(views.terrain, pos);
    let spec = spec_at(views, pos)?;
    if !spec.breakable() {
        return Err(Reject::Invalid("方块不可破坏"));
    }
    // 能否破坏与能否获得掉落分离：错工具或等级不足仍允许破坏，由 harvest_outcome 抑制掉落。
    let intent = TerrainIntent::Remove { pos, expect: None };
    let checked = TerrainDomain::check(views.terrain, &intent)?;
    plans.terrain = Some(checked.plan.clone());
    Ok(Part::of::<TerrainDomain>(&checked))
}

pub(crate) fn check_containers(
    views: &BaseViews<'_>,
    pos: [Coord; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let pos = home(views.terrain, pos);
    let spec = spec_at(views, pos)?;
    if views.containers.disposal(pos).is_some() {
        return Ok(super::disposal::clear(views, pos, plans));
    }
    if (spec.container.is_none()
        && mw_mod_containers::lock_slots(&spec.name).unwrap_or_default() == 0)
        || views.containers.chest(pos).is_none()
    {
        return Ok(Part {
            domain: CONTAINERS,
            reads: Vec::new(),
            writes: Vec::new(),
            ledger: Ledger::default(),
        });
    }
    let intent = BoxIntent::Clear { pos, expect: None };
    let checked = ContainersDomain::check(views.containers, &intent)?;
    plans.containers = Some(checked.plan.clone());
    Ok(Part::of::<ContainersDomain>(&checked))
}
