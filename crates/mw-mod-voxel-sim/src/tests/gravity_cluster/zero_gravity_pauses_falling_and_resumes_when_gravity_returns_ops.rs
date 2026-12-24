//! 从 `gravity_cluster` 拆出：`zero_gravity_pauses_falling_and_resumes_when_gravity_returns`、`non_neg_y_gravity_axes_drive_column_support_handoff_and_grid_fall`。

use super::*;

#[test]
fn zero_gravity_pauses_falling_and_resumes_when_gravity_returns() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    assert_eq!(state.gravity(), DEFAULT_GRAVITY);
    state.set_fall_mode(FallMode::Bodies);
    state.set_gravity([0.0, -0.02, 0.0]);
    host.put([2, 6, 2], host.sand);
    state.notify_changed(&host, [2, 6, 2]);

    let p0 = state.advance(&host, 3 * FALL_STEP_MS);
    assert!(p0.loose.is_empty());
    assert!(p0.sets.is_empty());
    assert!(p0.wakes.is_empty(), "零重力下不应因待查重力格空转唤醒");
    assert_eq!(state.pending_gravity(), 1, "队列保留待重力恢复后结算");

    // 恢复重力后立即移交；且重力设定不改变 v1 存档字节。
    let p1 = state.advance_with_gravity(&host, 4 * FALL_STEP_MS, None, DEFAULT_GRAVITY);
    assert_eq!(p1.loose, vec![vec![([2, 6, 2], host.sand)]]);
    let bytes = encode_v1(&state);
    let restored = decode_v1(&bytes).unwrap();
    assert_eq!(restored.gravity(), DEFAULT_GRAVITY);
    assert_eq!(encode_v1(&restored), bytes);
}

#[test]
fn non_neg_y_gravity_axes_drive_column_support_handoff_and_grid_fall() {
    // 1. +X 主导重力（Bodies 模式）：(5, 3, 2) 有石头挡住，(4, 3, 2) 贴着被撑住；
    //    (4, 4, 2) 沿 +X 是空气，独立移交；挖掉 (5, 3, 2) 后 (4, 3, 2) 才移交。
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    state.set_gravity([12.0, -3.0, 0.0]);
    host.put([5, 3, 2], STONE);
    host.put([4, 3, 2], host.sand);
    host.put([4, 4, 2], host.sand);
    state.notify_changed(&host, [4, 3, 2]);
    state.notify_changed(&host, [4, 4, 2]);

    let p1 = state.advance(&host, FALL_STEP_MS);
    assert!(p1.sets.is_empty());
    assert_eq!(p1.loose, vec![vec![([4, 4, 2], host.sand)]]);

    host.put([5, 3, 2], air());
    state.notify_changed(&host, [5, 3, 2]);
    let p2 = state.advance(&host, 2 * FALL_STEP_MS);
    assert_eq!(p2.loose, vec![vec![([4, 3, 2], host.sand)]]);

    // 2. +X 主导重力（Grid 模式）：整行 2 格沿 +X 同步移动一格，撞花碎裂。
    let mut gh = Host::new();
    let mut gs = PhysicsState::new();
    gs.set_gravity([10.0, 0.0, 0.0]);
    gh.put([1, 4, 2], gh.sand);
    gh.put([2, 4, 2], gh.sand);
    gh.put([4, 3, 2], STONE);
    gh.put([4, 4, 2], gh.flower);
    gs.notify_changed(&gh, [1, 4, 2]);
    gs.notify_changed(&gh, [2, 4, 2]);

    let g1 = gs.advance(&gh, FALL_STEP_MS);
    gh.apply(&g1);
    assert_eq!(gh.get([1, 4, 2]), air());
    assert_eq!(gh.get([2, 4, 2]), gh.sand);
    assert_eq!(gh.get([3, 4, 2]), gh.sand);

    let g2 = gs.advance(&gh, 2 * FALL_STEP_MS);
    gh.apply(&g2);
    assert_eq!(g2.broke, vec![([3, 4, 2], gh.sand)]);
    assert_eq!(gh.get([2, 4, 2]), air());
    assert_eq!(gh.get([3, 4, 2]), gh.sand);
    let g3 = gs.advance(&gh, 3 * FALL_STEP_MS);
    gh.apply(&g3);
    assert_eq!(g3.broke, vec![([3, 4, 2], gh.sand)]);
    assert_eq!(gh.get([3, 4, 2]), air());
    assert_eq!(gh.get([4, 4, 2]), gh.flower);

    for (g, expect_pos) in [([0.0, 15.0, 0.0], [2, 3, 2]), ([0.0, 0.0, -9.8], [2, 3, 2])] {
        let mut h = Host::new();
        let mut s = PhysicsState::new();
        s.set_fall_mode(FallMode::Bodies);
        s.set_gravity(g);
        h.put(expect_pos, h.sand);
        s.notify_changed(&h, expect_pos);
        let p = s.advance(&h, FALL_STEP_MS);
        assert_eq!(p.loose, vec![vec![(expect_pos, h.sand)]]);
    }
}
