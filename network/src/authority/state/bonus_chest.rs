//! 新建世界启用「生成奖励箱」时的首次一次性放置逻辑。

use super::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent, Kind as BoxKind, Plan as BoxPlan};
use mw_runtime::action::{Domain, ResKey};
use mw_runtime::RawCmd;
use mw_world::{BlockPos, AIR};

/// 奖励箱默认物资（纯底座通用物品键与数量，缺项跳过）。
const STARTER_SUPPLIES: &[(&str, u32)] = &[
    ("wood_planks", 12),
    ("stick", 8),
    ("torch", 6),
    ("stone_axe", 1),
    ("stone_pick", 1),
    ("bread", 4),
];

/// 在首次建档加载时为开启奖励箱的世界在出生点旁放置一只木箱并标记已生成。
pub(super) fn ensure_bonus_chest(st: &mut AuthorityState) -> Result<()> {
    if !st.server.srv_world.world_options.bonus_chest
        || st.server.srv_world.world_options.bonus_chest_placed
    {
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
        st.server.srv_world.world_options.bonus_chest_placed = true;
        return Ok(());
    };
    let Some(spot) = find_spot(st, spawn) else {
        return Ok(());
    };
    let payload = format!("place {} {} {} {chest_name}", spot[0], spot[1], spot[2]).into_bytes();
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    if st
        .world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: 0,
            expected_revision,
            payload,
        })
        .is_err()
    {
        return Ok(());
    }
    st.mark_chunk_dirty(BlockPos::new(spot[0], spot[1], spot[2]).chunk());
    let _ = super::refresh_publications(st);
    let reg = st.players.registry();
    let stacks: Vec<(ResKey, u32)> = STARTER_SUPPLIES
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
    st.server.srv_world.world_options.bonus_chest_placed = true;
    Ok(())
}

fn find_spot(st: &AuthorityState, spawn: [i64; 3]) -> Option<[Coord; 3]> {
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2), (1, 1), (-1, 1)] {
        let (x, z) = (spawn[0].saturating_add(dx), spawn[2].saturating_add(dz));
        let y = spawn[1];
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
    None
}
