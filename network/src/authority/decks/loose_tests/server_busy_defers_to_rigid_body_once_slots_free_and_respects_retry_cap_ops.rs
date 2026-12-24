//! 从 `loose_tests` 拆出：`server_busy_defers_to_rigid_body_once_slots_free_and_respects_retry_cap`。

use super::*;

#[test]
fn server_busy_defers_to_rigid_body_once_slots_free_and_respects_retry_cap() {
    // 1. 填满 LOOSE_MOST 个占位无核心下落体，迫使额外沙块收到 Stop::Busy 后先走 defer_loose。
    let mut put = Vec::new();
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 3, coord((i as i32 / 16) + 2));
        put.push((p, SAND));
    }
    let mut st = host_3x3(&put);
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 3, coord((i as i32 / 16) + 2));
        st.launch_loose(vec![vec![([p.x, p.y, p.z], SAND)]])
            .unwrap();
    }
    let extra = BlockPos::new(5, 6, 1);
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: rev + 1,
            expected_revision: rev,
            payload: b"place 5 6 1 base:sand".to_vec(),
        })
        .unwrap();
    st.mark_chunk_dirty(extra.chunk());
    st.launch_loose(vec![vec![([extra.x, extra.y, extra.z], SAND)]])
        .unwrap();

    // 配额未释放前不会立刻退化成逐格离散下落。
    st.world.advance(60).unwrap();
    st.step_physics().unwrap();
    assert_eq!(block_at(&st, extra), SAND, "瞬态 Busy 不应立刻退化逐格落格");
    assert_eq!(block_at(&st, extra.offset([0, -1, 0])), AIR);

    // 推进车队让前批落地释放配额后，extra 自动经刚体下落并最终落到地面。
    let mut extra_used_rigid = false;
    let initial_keys: std::collections::BTreeSet<_> =
        st.decks.yard.as_ref().unwrap().fleet.keys().collect();
    for _ in 0..80 {
        tick(&mut st, 50);
        if let Some(yard) = st.decks.yard.as_ref() {
            if yard.fleet.keys().any(|k| !initial_keys.contains(&k)) {
                extra_used_rigid = true;
            }
        }
        if block_at(&st, BlockPos::new(5, 1, 1)) == SAND
            && st.decks.yard.as_ref().unwrap().fleet.is_empty()
        {
            break;
        }
    }
    assert!(extra_used_rigid, "配额释放后 extra 应经刚体物理下落");
    assert_eq!(block_at(&st, extra), AIR);
    assert_eq!(block_at(&st, BlockPos::new(5, 1, 1)), SAND);

    // 2. 若持续被阻塞超过 MAX_LOOSE_DEFERS 且配额一直不释放，仍能自动回退逐格兜底不卡死。
    let mut stuck_put = Vec::new();
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 12, coord((i as i32 / 16) + 2));
        stuck_put.push((p, SAND));
    }
    let mut st2 = host_3x3(&stuck_put);
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 12, coord((i as i32 / 16) + 2));
        st2.launch_loose(vec![vec![([p.x, p.y, p.z], SAND)]])
            .unwrap();
    }
    let cap_pos = BlockPos::new(5, 4, 1);
    let rev2 = st2.world.revision(TERRAIN_ID).unwrap();
    st2.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: rev2 + 1,
            expected_revision: rev2,
            payload: b"place 5 4 1 base:sand".to_vec(),
        })
        .unwrap();
    st2.mark_chunk_dirty(cap_pos.chunk());
    for _ in 0..(usize::from(mw_mod_voxel_sim::MAX_LOOSE_DEFERS) + 6) {
        st2.world.advance(60).unwrap();
        st2.step_physics().unwrap();
    }
    assert_eq!(
        block_at(&st2, cap_pos),
        AIR,
        "超过重试上限后应自动兜底离开原格"
    );
}
