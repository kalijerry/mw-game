//! 铁甲蒸汽海战可选玩法包的服务端接线：挂载模块、一次性放置开局船厂补给箱与记录打捞进度。

use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent, Kind as BoxKind, Plan as BoxPlan};
use mw_packs::naval::{data, NavalModule, NavalSnapshot, NAVAL_ID};
use mw_runtime::action::{Domain, ResKey};
use mw_runtime::{ModuleSet, PackPlan, RawCmd};
use mw_world::{BlockPos, AIR};

/// 仅在世界启用 `naval` 玩法包时挂载模块（主维度单份）。
pub(in crate::authority) fn attach(set: &mut ModuleSet, plan: &PackPlan) {
    if plan.contains("naval") {
        set.add(NavalModule);
    }
}

/// 当前维度是否挂载了 `naval` 玩法包。
pub(in crate::authority) fn active(st: &AuthorityState) -> bool {
    st.world.snapshot_of::<NavalSnapshot>(NAVAL_ID).is_some()
}

/// 首次开服时在出生点旁放置一次船厂补给箱（位置与通用奖励箱错开），并持久化完成标记。
pub(in crate::authority) fn ensure_starter_chest(st: &mut AuthorityState) -> Result<()> {
    let Some((_, snap)) = st.world.snapshot_of::<NavalSnapshot>(NAVAL_ID) else {
        return Ok(());
    };
    if snap.starter_placed {
        return Ok(());
    }
    let Some(spawn) = st.server.spawn else {
        return Ok(());
    };
    let Some(chest_name) = st
        .catalog
        .block_names
        .iter()
        .find(|n| {
            matches!(
                n.as_str(),
                "base:chest" | "base:wooden_chest" | "base:crate"
            )
        })
        .cloned()
    else {
        mark_starter_done(st);
        return Ok(());
    };
    let Some(spot) = find_spot(st, spawn) else {
        return Ok(());
    };
    let payload = format!("place {} {} {} {chest_name}", spot[0], spot[1], spot[2]).into_bytes();
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    if let Err(err) = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: crate::authority::writers::NAVAL_STARTER_TERRAIN,
        op: expected_revision.saturating_add(1),
        expected_revision,
        payload,
    }) {
        eprintln!("mw-network: failed to place naval starter chest: {err:?}");
        return Ok(());
    }
    st.mark_chunk_dirty(BlockPos::new(spot[0], spot[1], spot[2]).chunk());
    let _ = crate::authority::state::refresh_publications(st);
    let reg = st.players.registry();
    let stacks: Vec<(ResKey, u32)> = data::STARTER_SUPPLIES
        .iter()
        .filter(|(k, _)| reg.id(k).is_some())
        .map(|(k, n)| (ResKey::plain(*k), *n))
        .collect();
    let create = BoxIntent::Create {
        pos: spot,
        kind: BoxKind::Chest,
        slots: 27,
    };
    if let Ok(checked) = ContainersDomain::check(&st.chests.containers, &create) {
        let mut stage = mw_mod_containers::ContainersStage::default();
        let _ = ContainersDomain::apply(&st.chests.containers, &mut stage, &checked.plan);
        let _ = ContainersDomain::apply(
            &st.chests.containers,
            &mut stage,
            &BoxPlan::Put { pos: spot, stacks },
        );
        let now = st.world.now_ms();
        st.chests.commit(stage, now);
    }
    mark_starter_done(st);
    Ok(())
}

/// 敌舰残骸释放打捞物料后累计沉舰计数，并向在线队伍发送 `naval:salvage` 任务信号。
pub(in crate::authority) fn record_wreck_salvage(st: &mut AuthorityState, tier: u8) {
    if !active(st) {
        return;
    }
    let expected_revision = st.world.revision(NAVAL_ID).unwrap_or(0);
    if let Err(err) = st.world.submit(RawCmd {
        target: NAVAL_ID.into(),
        player: crate::authority::writers::NAVAL_PACK,
        op: expected_revision.saturating_add(1),
        expected_revision,
        payload: format!("wreck {tier}").into_bytes(),
    }) {
        eprintln!("mw-network: failed to record naval wreck salvage: {err:?}");
    }
    crate::authority::quest::watch::signal_online(st, "naval:salvage", 1);
}

fn mark_starter_done(st: &mut AuthorityState) {
    let expected_revision = st.world.revision(NAVAL_ID).unwrap_or(0);
    if let Err(err) = st.world.submit(RawCmd {
        target: NAVAL_ID.into(),
        player: crate::authority::writers::NAVAL_PACK,
        op: expected_revision.saturating_add(1),
        expected_revision,
        payload: b"starter_done".to_vec(),
    }) {
        eprintln!("mw-network: failed to mark naval starter chest done: {err:?}");
    }
}

fn find_spot(st: &AuthorityState, spawn: [i64; 3]) -> Option<[Coord; 3]> {
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    for (dx, dz) in [(0, 3), (3, 0), (-3, 0), (0, -3), (2, 2), (-2, 2)] {
        let (x, z) = (spawn[0].saturating_add(dx), spawn[2].saturating_add(dz));
        for dy in [0, 1] {
            let y = spawn[1].saturating_add(dy);
            let at = BlockPos::new(x, y, z);
            let below = BlockPos::new(x, y.saturating_sub(1), z);
            let open = terrain
                .chunks
                .get(&at.chunk())
                .is_some_and(|c| c.get(at.local()) == AIR);
            let solid = terrain
                .chunks
                .get(&below.chunk())
                .is_some_and(|c| c.get(below.local()) != AIR);
            if open && solid {
                return Some([x, y, z]);
            }
        }
    }
    None
}
