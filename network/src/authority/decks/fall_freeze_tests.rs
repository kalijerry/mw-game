//! 服务端附着空间重力方块模拟距离冻结、登站激活与强制加载区块无损恢复测试。

use super::fall_tests::{add_vacuum_ring, build_host, find_sand_u, step_ticks, SAND};
use crate::authority::{hash_ticket, Aboard};
use mw_coord::Coord;
use mw_ring::RingShape;
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos, AIR};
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

#[test]
fn save_reload_preserves_frozen_pending_and_dormant_queues() {
    use super::Decks;
    use mw_save::ChunkStore;

    let dir = std::env::temp_dir().join(format!("mw-space-fall-queues-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut st = build_host();
    let blocks = st.deck_blocks().unwrap();
    // 原点放一名在线玩家使远端环处于冻结态（保留 pending 队列）。
    st.grants
        .grant(
            hash_ticket(&[1; 32]),
            PlayerId(1),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.stand_for_test(PlayerId(1), [0.5f32, 1.0, 0.5]);

    let far_ring = add_vacuum_ring(&mut st, [20_000.0, 200.0, 0.0], 16.0);
    let rest_ring = add_vacuum_ring(&mut st, [0.0, 200.0, 0.0], 0.0);
    let start = BlockPos::new(20, 5, 10);
    st.decks
        .set_on_ring(far_ring, start, SAND, &*blocks)
        .unwrap();
    st.decks
        .set_on_ring(rest_ring, start, SAND, &*blocks)
        .unwrap();
    // 推进几拍：rest_ring 转为 dormant 休眠队列，far_ring 因超出模拟距离停留在 pending 队列。
    step_ticks(&mut st, 10);
    assert_eq!(st.decks.fall.body_count(), 0);
    assert!(st.decks.fall.sim.pending_count(far_ring) > 0);
    assert!(st.decks.fall.sim.dormant_count(rest_ring) > 0);

    let mut store = mw_save::DirStore::create(&dir, &*blocks, Default::default()).unwrap();
    store.begin_batch();
    st.decks.save(&mut store, &*blocks).unwrap();
    store.flush().unwrap();

    // 重载后应完整保留 pending 与 dormant 队列：无活动体也必须落盘与恢复。
    let mut reopened = build_host();
    let mut store2 = mw_save::DirStore::open(&dir, &*blocks).unwrap();
    reopened.decks = Decks::open(&mut store2, &*blocks).unwrap();
    assert!(
        reopened.decks.fall.sim.pending_count(far_ring) > 0,
        "跨存读档应保留冻结远端空间的 pending 队列"
    );
    assert!(
        reopened.decks.fall.sim.dormant_count(rest_ring) > 0,
        "跨存读档应保留零重力停转空间的 dormant 队列"
    );

    // 读档后放开模拟范围（无玩家限制），先推进几拍：
    // far_ring 的 pending 队列立即恢复推进，rest_ring 仍停转故保持悬停且重入 dormant。
    step_ticks(&mut reopened, 5);
    assert_eq!(
        reopened.decks.spaces.get(rest_ring).unwrap().get(start),
        SAND,
        "停转真空环读档后未启转前仍须保持悬停"
    );
    // 启转 rest_ring 后，参考系签名变化自动唤醒休眠沙块并落定。
    if let Some(ring) = reopened.decks.rings.get_mut(&rest_ring) {
        ring.drive = mw_motion::Drive::steady(0, 0.0, 1.0 / 16.0);
    }
    step_ticks(&mut reopened, 60);
    assert!(
        find_sand_u(&reopened, far_ring, 10).is_some(),
        "读档恢复后的 pending 远端环沙块应正常落定"
    );
    assert!(
        find_sand_u(&reopened, rest_ring, 10).is_some(),
        "读档恢复后的 dormant 停转环启转后应唤醒并落定"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_non_origin_host_evacuates_using_last_placed_with_world_pos_and_velocity() {
    let mut st = build_host();
    let blocks = st.deck_blocks().unwrap();
    let center = [1_000.0, 200.0, -500.0];
    let key = add_vacuum_ring(&mut st, center, 16.0);
    let start = BlockPos::new(20, 8, 10);
    st.decks.set_on_ring(key, start, SAND, &*blocks).unwrap();

    for _ in 0..20 {
        step_ticks(&mut st, 1);
        if st.decks.fall.body_count() == 1 {
            break;
        }
    }
    assert_eq!(st.decks.fall.body_count(), 1);

    // 模拟宿主空间在未显式调用 evacuate_space_fall 的情况下直接消失。
    st.decks.spaces.remove(key);
    st.decks.rings.remove(&key);
    st.step_space_fall().unwrap();
    assert_eq!(st.decks.fall.body_count(), 0);

    let yard = st.decks.yard.as_ref().expect("撤出应交接给外层车队");
    let loose_key = yard
        .loose_keys
        .iter()
        .next()
        .copied()
        .expect("缺失宿主空间的空中沙块应交接为外层无核心刚体");
    let pose = yard.fleet.pose(loose_key).expect("外层刚体姿态存在");
    let dist_from_center = ((pose.at[0] - center[0]).powi(2)
        + (pose.at[1] - center[1]).powi(2)
        + (pose.at[2] - center[2]).powi(2))
    .sqrt();
    let speed =
        (pose.velocity[0].powi(2) + pose.velocity[1].powi(2) + pose.velocity[2].powi(2)).sqrt();
    assert!(
        dist_from_center < 120.0,
        "缺失非原点宿主应经 last_placed 换算到真实世界位置，而非误落原点附近：{:?}",
        pose.at
    );
    assert!(
        speed > 1.0,
        "缺失非原点宿主撤出应保留旋转大环真实切向速度，实得 {speed:.3}"
    );
}

#[test]
fn spinning_up_a_resting_ring_wakes_sand_and_flings_it_to_the_deck() {
    let mut st = build_host();
    let blocks = st.deck_blocks().unwrap();
    let ring = add_vacuum_ring(&mut st, [0.0, 200.0, 0.0], 0.0);
    let start = BlockPos::new(20, 5, 10);
    st.decks.set_on_ring(ring, start, SAND, &*blocks).unwrap();
    step_ticks(&mut st, 25);
    assert_eq!(st.decks.spaces.get(ring).unwrap().get(start), SAND);
    assert_eq!(st.decks.fall.body_count(), 0);

    st.decks.rings.get_mut(&ring).unwrap().drive = mw_motion::Drive::steady(0, 0.0, 1.0 / 20.0);
    let mut max_down_speed = 0.0f64;
    for _ in 0..80 {
        step_ticks(&mut st, 1);
        if let Some(body) = st.decks.fall.bodies().next() {
            max_down_speed = max_down_speed.max(-body.vel[1]);
        } else if max_down_speed > 0.0 {
            break;
        }
    }
    assert!(
        max_down_speed > 0.5,
        "离心加速度下沙块应明显加速向内甲板，实得 {max_down_speed:.3}"
    );
    assert_eq!(st.decks.fall.body_count(), 0);
    assert_eq!(st.decks.spaces.get(ring).unwrap().get(start), AIR);
    assert!(find_sand_u(&st, ring, 10).is_some(), "应落定到内甲板");
}
