//! 载具与大环挖掘掉落的载荷构造、原子日志提交与失败回滚。

use super::act_terrain::LocalTerrain;
use super::handoff_hook::Part;
use super::state::AuthorityState;
use super::terrain::bulk::ChunkEdits;
use anyhow::{bail, Context, Result};
use mw_actions::reach::{check_sight_shaped, Sight};
use mw_mod_drops::{DropLocation, DropsStage, DROPS_ID};
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::Stage;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::SpaceKey;
use mw_world::state::Aabb;
use mw_world::{BlockId, BlockPos};

type Cause<'a> = ((PlayerId, OpId, Digest), &'a [u8]);

const EYE: f32 = 1.62;

/// 为目标空间构造挖掘掉落载荷；空差量返回 `None`。
pub(super) fn build_payload(
    st: &AuthorityState,
    space: u32,
    stage: &DropsStage,
) -> Result<Option<Vec<u8>>> {
    if Stage::is_empty(stage) {
        return Ok(None);
    }
    let loc = DropLocation::in_space(st.cur_dim.as_str(), space);
    Ok(Some(super::exec_throw::payload_in(st, Some(&loc), stage)?))
}

/// 原子写入日志并提交掉落；掉落提交失败时作废日志、回退修订与原方块，不留下半成品。
#[allow(clippy::too_many_arguments)]
pub(super) fn commit_with_drops(
    st: &mut AuthorityState,
    cause: Cause<'_>,
    mut extra: Vec<Part>,
    drops_payload: Option<Vec<u8>>,
    key: SpaceKey,
    at: BlockPos,
    old_block: Option<BlockId>,
    ring: bool,
) -> Result<()> {
    let ((player, op, _), _) = cause;
    let prev_rev = st.decks.revision();
    if let Some(payload) = &drops_payload {
        extra.push(st.world_part(DROPS_ID, (player.0, op.0), payload));
    }
    let logged = st.commit_decks_logged(Some(cause), &ChunkEdits::new(), extra)?;
    if let Some(payload) = drops_payload {
        let expected_revision = st.world.revision(DROPS_ID).unwrap_or(0);
        if let Err(e) = st.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        }) {
            let now = st.world.now_ms();
            st.void_logged(logged, player, op, now);
            if let Some(old) = old_block {
                revert_cell(st, key, at, old, ring, prev_rev);
            } else {
                st.rollback_space_edit(key, prev_rev);
            }
            bail!("submit failed: {e:?}");
        }
    }
    Ok(())
}

fn revert_cell(
    st: &mut AuthorityState,
    key: SpaceKey,
    at: BlockPos,
    old: BlockId,
    ring: bool,
    prev_rev: u64,
) {
    if let Ok(blocks) = st.physics_blocks() {
        if ring {
            let _ = st.decks.set_on_ring(key, at, old, &*blocks);
        } else if let Some((yard, spaces)) = st.decks.parts() {
            if let Some(space) = spaces.get_mut(key) {
                space.set(at, old);
                let _ = yard.fleet.edited(spaces, &yard.catalog, key, at);
            }
        }
    }
    st.rollback_space_edit(key, prev_rev);
}

/// 若要提交掉落，先读取目标格原方块以便掉落提交失败时精确恢复。
pub(super) fn read_old_block(
    st: &AuthorityState,
    key: SpaceKey,
    at: BlockPos,
    ring: bool,
) -> Option<BlockId> {
    let space = if ring {
        st.decks.ring(key)?.1
    } else {
        st.decks.craft(key)?.1
    };
    Some(space.get(at))
}

/// 站在主世界 `world` 的人在载具坐标里的脚底。眼睛的位置要对，所以先换眼睛再减去眼高。
pub(super) fn beside(st: &AuthorityState, key: SpaceKey, world: [f32; 3]) -> Result<[f32; 3]> {
    let eye = [world[0], world[1] + EYE, world[2]].map(f64::from);
    let inner = st.decks.point_in(key, eye).context("没有这辆载具")?;
    let inner = inner.map(|v| v as f32);
    Ok([inner[0], inner[1] - EYE, inner[2]])
}

/// 主世界 `a` 到 `b` 之间的方块。
pub(super) fn ground(st: &AuthorityState, a: [i32; 3], b: [i32; 3]) -> Result<LocalTerrain> {
    let lo = std::array::from_fn(|i| a[i].min(b[i]));
    let hi = std::array::from_fn(|i| a[i].max(b[i]));
    let snapshot = st.terrain_snapshot()?;
    let table = &st.block_table;
    Ok(LocalTerrain::gather(
        snapshot,
        table,
        &st.chunk_revs,
        lo,
        hi,
    ))
}

/// 人和载具上被点的那一格（此刻在主世界的 `spot`）之间没有隔着地形。
pub(super) fn in_sight(st: &AuthorityState, feet: [f32; 3], spot: [i32; 3]) -> Result<()> {
    let eye = [feet[0], feet[1] + EYE, feet[2]];
    let terrain = ground(st, eye.map(|v| v.floor() as i32), spot)?;
    let boxes = |p: [i32; 3]| match p == spot {
        true => vec![Aabb::FULL],
        false => terrain.sight_boxes(p),
    };
    check_sight_shaped(eye, spot, Sight::Block, &boxes).map_err(|e| match e {
        mw_runtime::action::Reject::NoLineOfSight => anyhow::anyhow!("被挡住了"),
        mw_runtime::action::Reject::OutOfReach => anyhow::anyhow!("太远了"),
        other => anyhow::anyhow!("{other}"),
    })
}
