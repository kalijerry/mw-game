//! 服务端附着空间重力方块模拟距离冻结、登站激活与强制加载区块无损恢复测试。

use super::fall_tests::{add_vacuum_ring, build_host, find_sand_u, step_ticks, SAND};
use crate::authority::{hash_ticket, Aboard};
use mw_coord::Coord;
use mw_ring::RingShape;
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

#[test]
fn server_distance_freeze_and_lossless_resume() {
    let mut st = build_host();
    let blocks = st.deck_blocks().unwrap();
    let ring_a = add_vacuum_ring(&mut st, [10_000.0, 200.0, 0.0], 16.0);
    let ring_b = add_vacuum_ring(&mut st, [20_000.0, 200.0, 0.0], 16.0);
    let start = BlockPos::new(20, 5, 10);
    st.decks.set_on_ring(ring_a, start, SAND, &*blocks).unwrap();
    st.decks.set_on_ring(ring_b, start, SAND, &*blocks).unwrap();

    // 在原点放一名静止在线玩家，确保 sim_range 生效且覆盖原点附近；另让玩家 9 登上 ring_a。
    // ring_a 因有人乘载而活跃推进，远处无人的 ring_b 必须保持冻结。
    st.grants
        .grant(
            hash_ticket(&[1; 32]),
            PlayerId(1),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.stand_for_test(PlayerId(1), [0.5f32, 1.0, 0.5]);

    let ticket = hash_ticket(&[9; 32]);
    let deck_a = st
        .decks
        .at(ring_a.0, st.world.now_ms())
        .unwrap()
        .placed
        .point_out([20.5, 0.0, 10.5]);
    // 授予玩家 9 沿 ring_a 环周（X-Y 平面）旋转经过的区块，确保乘员持续在线。
    let ring_a_cx: Coord = 10_000 / 16;
    for dcx in -6..=6 {
        for cy in 7..=18 {
            for cz in -1..=1 {
                st.grants
                    .grant(
                        ticket,
                        PlayerId(9),
                        1,
                        ChunkPos::new(ring_a_cx + dcx, cy, cz),
                    )
                    .unwrap();
            }
        }
    }
    st.stand_for_test(PlayerId(9), deck_a.map(|v| v as f32));
    st.board_for_test(
        PlayerId(9),
        Aboard {
            space: ring_a.0,
            feet: [20.5, 0.0, 10.5],
            yaw: 0.0,
            pitch: 0.0,
        },
    );

    step_ticks(&mut st, 50);
    assert!(
        find_sand_u(&st, ring_a, 10).is_some(),
        "有人登站的 ring_a 应正常完成下落落定"
    );
    assert_eq!(
        st.decks.spaces.get(ring_b).unwrap().get(start),
        SAND,
        "无人且超出模拟范围的 ring_b 必须冻结"
    );

    // 仅强载环心空洞区块不得激活远端大环。
    let shape = RingShape::legacy();
    let ring_b_cx: Coord = 20_000 / 16;
    st.set_forced_sim_chunks(BTreeSet::from([ChunkPos::new(ring_b_cx, 200 / 16, 0)]));
    step_ticks(&mut st, 20);
    assert_eq!(
        st.decks.spaces.get(ring_b).unwrap().get(start),
        SAND,
        "仅强载环心空洞不得激活远端大环"
    );

    // 强载 ring_b 甲板区块后无损恢复推进并完成落定。
    let deck_y = ((200.0 - (shape.radius() - shape.rim())) / 16.0).floor() as Coord;
    st.set_forced_sim_chunks(BTreeSet::from([ChunkPos::new(ring_b_cx, deck_y, 0)]));
    step_ticks(&mut st, 60);
    assert!(
        find_sand_u(&st, ring_b, 10).is_some(),
        "强载甲板区块后远端大环应无损恢复并完成落定"
    );
}
