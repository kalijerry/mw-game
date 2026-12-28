//! 外域里的落脚点：载入出生那一列、找地面、放返航信标。
use super::super::{handoff::Ledger, state::AuthorityState, terrain::TERRAIN_ID};
use super::name_at;
use anyhow::{bail, Result};
use mw_coord::{coord, Coord};
use mw_journal::Handoff;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_voyage::capsule::BEACON;
use mw_world::BlockPos;

/// 找落脚点时向上看到的高度。
const SKY: i32 = 128;

/// 载入当前维度里主世界出生点那一列（连右边两格），返回它的水平坐标。
fn load_column(st: &mut AuthorityState) -> Result<[Coord; 2]> {
    let spawn = st.server.spawn.unwrap_or_default().map(|v| v as Coord);
    let (mut x, mut z) = (spawn[0], spawn[2]);
    // 浮礁带大半是虚空：挪到最近的那座岛上。
    if st.route.cur_dim.as_str() == mw_voyage::reef::DIMENSION {
        let seed =
            mw_worldgen::dimension::derive_seed(st.server.world_seed as i64, &st.route.cur_dim);
        let Some((a, b)) = mw_voyage::reef::landing_column(seed, x, z) else {
            bail!("附近没有浮礁");
        };
        (x, z) = (a, b);
    }
    for y in (0..SKY).step_by(mw_world::CHUNK_SIZE as usize) {
        for dx in [0, 2] {
            st.ensure_resident(BlockPos::new(x + dx, coord(y), z).chunk())?;
        }
    }
    Ok([x, z])
}

/// 已载入的一列里最高的、头顶是空气的方块高度。
fn floor(st: &AuthorityState, x: Coord, z: Coord) -> Option<i32> {
    (1..SKY - 2).rev().find(|&y| {
        name_at(st, [x, coord(y), z]).is_some_and(|n| n != "base:air")
            && name_at(st, [x, coord(y + 1), z]).as_deref() == Some("base:air")
    })
}

/// 从没去过、也没有出生点的额外维度（例如没坐远行舱就 `/dim` 过去）：先定一个出生点，
/// 不然没有任何区块可站，客户端永远进不去。
pub(in crate::authority) fn seed_spawn(st: &mut AuthorityState) -> Result<()> {
    if st.route.cur_dim.is_main() || st.spawn_point().is_some() {
        return Ok(());
    }
    let [x, z] = load_column(st)?;
    if let Some(stand) = floor(st, x, z) {
        st.route
            .dim_spawns
            .insert(st.route.cur_dim.clone(), [x, i64::from(stand), z]);
    }
    Ok(())
}

/// 在当前换进的外域里找一处地面放信标，并把它记作该维度的出生点。
pub(super) fn place_beacon(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
) -> Result<()> {
    let [x, z] = load_column(st)?;
    // 落脚处和右边两格的信标都要站在实地上、头顶留空。
    let (Some(stand), Some(ground)) = (floor(st, x, z), floor(st, x + 2, z)) else {
        bail!("外域出生处找不到地面");
    };
    let cell = [x + 2, coord(ground + 1), z];
    let chunk = BlockPos::new(cell[0], cell[1], cell[2]).chunk();
    // 只看授权规则，不看视距：玩家这时还在本土，起航台离外域出生处可以很远。
    let (player, op, now, _) = who;
    if !st.grants.owns(player, chunk) {
        bail!("chunk access denied");
    }
    let payload = format!("place {} {} {} {BEACON}", cell[0], cell[1], cell[2]).into_bytes();
    let part = st.world_part(TERRAIN_ID, (player.0, op.0), &payload);
    let game = (player, op, st.world.now_ms(), who.3);
    let logged = st.log_parts(Ledger::Command, game, Handoff::None, vec![part], &[])?;
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let done = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload,
    });
    if let Err(e) = done {
        st.void_logged(logged, player, op, now);
        bail!("beacon submit failed: {e:?}");
    }
    st.mark_chunk_dirty(chunk);
    st.route
        .dim_spawns
        .insert(st.route.cur_dim.clone(), [x, i64::from(stand), z]);
    Ok(())
}
