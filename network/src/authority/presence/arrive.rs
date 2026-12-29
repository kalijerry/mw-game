//! 把已入场的玩家送到指定位置：`/tp`、路标、回家和巨构停靠点共用。
//! 按玩家号核对，房主替别人传送时不需要对方的票据。

use crate::authority::state::AuthorityState;
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

/// 身体半宽。
const HALF_WIDTH: f64 = 0.3;
/// 落点在方块里时最多往上找这么多格，和客户端一侧的抬升上限一致。
const LIFT_MAX: i32 = 96;

/// 站在 `feet` 时身体连同脚下、头顶一格压到的区块。站在区块交界上时最多横跨四列。
pub(in crate::authority) fn body_chunks(feet: [f64; 3]) -> BTreeSet<ChunkPos> {
    let [x, y, z] = feet;
    let cell = |v: f64| v.floor() as Coord;
    let mut out = BTreeSet::new();
    for dx in [-HALF_WIDTH, HALF_WIDTH] {
        for dz in [-HALF_WIDTH, HALF_WIDTH] {
            for dy in -1..=2 {
                out.insert(BlockPos::new(cell(x + dx), cell(y) + dy, cell(z + dz)).chunk());
            }
        }
    }
    out
}

/// 目的地可能很远：先把兴趣范围挪过去、载入脚下的区块，去不成再挪回来，人不动。
pub(in crate::authority) fn arrive(
    st: &mut AuthorityState,
    player: PlayerId,
    feet: [f64; 3],
) -> Result<()> {
    let from = st.player_feet(player).context("player has not joined")?;
    // 只有按区域授权时才有兴趣范围可挪；准不准去由下面的传送核对。
    st.grants.approach(player, feet);
    let [x, y, z] = feet;
    // 落点在方块里就按整格往上抬，直到站得下。
    let lifted = (1..=LIFT_MAX).map(|up| [x, y.floor() + f64::from(up), z]);
    for feet in std::iter::once(feet).chain(lifted) {
        for chunk in body_chunks(feet) {
            if st.grants.allowed(player, chunk) {
                // 载不出来的话下面的传送会拒绝。
                let _ = st.ensure_resident(chunk);
            }
        }
        if st.land_player(player, feet) {
            return Ok(());
        }
    }
    st.grants.track_position(player, from);
    anyhow::bail!("unsafe or unauthorized destination")
}

/// 核对精确落点（不向上抬升）；确认可站立后再调用 [`arrive`]，否则还原兴趣范围。
pub(in crate::authority) fn arrive_exact(
    st: &mut AuthorityState,
    player: PlayerId,
    feet: [f64; 3],
) -> std::result::Result<(), &'static str> {
    let from = st.player_feet(player).ok_or("not_joined")?;
    st.grants.approach(player, feet);
    let chunks = body_chunks(feet);
    if !chunks.iter().all(|&c| st.grants.allowed(player, c)) {
        st.grants.track_position(player, from);
        return Err("unauthorized");
    }
    for chunk in chunks {
        let _ = st.ensure_resident(chunk);
    }
    if !super::motion::clear_for(st, player, feet) {
        st.grants.track_position(player, from);
        return Err("blocked");
    }
    arrive(st, player, feet).map_err(|_| "blocked")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{hash_ticket, PlayerMove, TerrainModule};
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_world::{BlockId, Chunk, LocalPos, NameTable};
    use std::sync::Arc;

    #[test]
    fn standing_on_a_chunk_corner_needs_all_four_columns() {
        assert_eq!(body_chunks([8.5, 5.0, 8.5]).len(), 1);
        let far = 99_900_000_000i64;
        let got = body_chunks([far as f64, 5.0, -far as f64]);
        let (x, z) = (far / 16, -far / 16);
        for at in [(x, z), (x - 1, z), (x, z - 1), (x - 1, z - 1)] {
            assert!(got.contains(&ChunkPos::new(at.0, 0, at.1)), "{at:?}");
        }
        assert_eq!(got.len(), 4);
    }

    #[test]
    fn arriving_moves_the_player_only_onto_clear_ground() -> Result<()> {
        let ticket = [44; 32];
        let me = PlayerId(1);
        let pos = ChunkPos::new(0, 0, 0);
        let names = Arc::new(NameTable::from_names(vec![
            "base:air".into(),
            "base:stone".into(),
        ]));
        let mut chunk = Chunk::default();
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(LocalPos::new(x, 0, z), BlockId(1));
            }
        }
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new((*names).clone(), [(pos, chunk)].into()));
        let mut st = AuthorityState::for_test(
            modules.build(WorldConfig::default()).unwrap(),
            names.clone(),
            names,
            Default::default(),
            Default::default(),
        );
        st.server.spawn = Some([2, 0, 2]);
        st.grants.grant(hash_ticket(&ticket), me, 1, pos)?;
        let scope = crate::dimension::DimScope::main();
        let joined = st.update_presence(&ticket, &scope, Default::default())?;
        // 位姿发布出去之后服务端才认得玩家站在哪。
        st.update_presence(
            &ticket,
            &scope,
            PlayerMove {
                lease: joined.lease,
                sequence: 1,
                pose: Some(joined.pose),
            },
        )?;

        // 去没授权的区块：拒绝，人不动。
        let before = st.player_feet(me).context("joined")?;
        assert!(arrive(&mut st, me, [99.5, 1.0, 9.5]).is_err());
        assert_eq!(st.player_feet(me), Some(before));

        // 落在石头里：抬到石头上面。
        arrive(&mut st, me, [9.5, 0.0, 9.5])?;
        assert_eq!(st.player_feet(me), Some([9.5, 1.0, 9.5]));

        arrive(&mut st, me, [9.5, 1.0, 9.5])?;
        assert_eq!(st.player_feet(me), Some([9.5, 1.0, 9.5]));
        Ok(())
    }
}
