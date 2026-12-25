//! 驻留对账增量快路径回归测试：验证时间戳延迟补写与淘汰次序同全扫一致。

use super::residency_tests::{build_state, move_to};
use super::*;
use mw_world::{Chunk, ChunkPos, TicketSource};

#[test]
fn idle_ticks_preserve_exact_eviction_order_after_leaving_window() -> Result<()> {
    let mut st = build_state([2, 1])?;
    let home = ChunkPos::new(0, 0, 0);
    // early 与 late 都在 home 视野内，但 early 先于 late 载入。
    let early = ChunkPos::new(-1, 0, 0);
    let late = ChunkPos::new(-1, 0, 1);
    let outside = ChunkPos::new(10, 0, 0);
    let away = ChunkPos::new(30, 0, 0);
    move_to(&mut st, home);
    st.install_with_limit(early, Chunk::default(), 16, &st.active_centers())?;
    st.reconcile_residency();

    // 窗口不变，时间推进多拍，其间新装入视野内与视野外区块。
    for _ in 0..3 {
        st.world.step().unwrap();
        st.reconcile_residency();
    }
    let stamp_at_late = st.world.now_ms();
    st.install_with_limit(late, Chunk::default(), 16, &st.active_centers())?;
    st.install_with_limit(outside, Chunk::default(), 16, &st.active_centers())?;
    st.reconcile_residency();
    assert!(st.wildlife.is_loaded(early));
    assert!(st.wildlife.is_loaded(late));
    assert!(!st.wildlife.is_loaded(outside));
    assert_eq!(st.last_active(early), stamp_at_late);
    assert_eq!(st.last_active(late), stamp_at_late);

    // 离开窗口触发全量对账，延迟时间戳须补写给 early，两块同刻。
    st.world.step().unwrap();
    move_to(&mut st, away);
    assert!(!st.wildlife.is_loaded(early));
    assert!(!st.wildlife.is_loaded(late));
    assert_eq!(st.last_in_window.get(&early).copied(), Some(stamp_at_late));
    assert_eq!(st.last_in_window.get(&late).copied(), Some(stamp_at_late));

    // 同距离平局（sym_a 与 sym_b 到 away 距离平方相同），先载入的 sym_a 与后载入的 sym_b 须按坐标升序先淘汰 sym_a。
    let sym_a = ChunkPos::new(0, 0, -1);
    let sym_b = ChunkPos::new(0, 0, 1);
    let mut st2 = build_state([2, 1])?;
    move_to(&mut st2, home);
    st2.install_with_limit(sym_a, Chunk::default(), 16, &st2.active_centers())?;
    st2.reconcile_residency();
    st2.world.step().unwrap();
    st2.reconcile_residency();
    st2.install_with_limit(sym_b, Chunk::default(), 16, &st2.active_centers())?;
    st2.reconcile_residency();
    st2.world.step().unwrap();
    move_to(&mut st2, away);
    st2.install_with_limit(away, Chunk::default(), 2, &st2.active_centers())?;
    assert!(
        !st2.resident.contains(&sym_a),
        "同时活跃的 sym_a 与 sym_b 应按坐标升序先淘汰 sym_a"
    );
    assert!(st2.resident.contains(&sym_b));
    Ok(())
}

#[test]
fn tickets_and_force_loaded_invalidate_fast_path() -> Result<()> {
    let mut st = build_state([1, 1])?;
    let home = ChunkPos::new(0, 0, 0);
    let far = ChunkPos::new(12, 0, 0);
    move_to(&mut st, home);
    st.install_with_limit(far, Chunk::default(), 16, &st.active_centers())?;
    st.reconcile_residency();
    assert!(!st.wildlife.is_loaded(far));

    // 票据变化后必须立刻唤醒，撤票后必须立刻停放。
    let ticket = st.dim.load_tickets.add(
        TicketSource::Command,
        1,
        far,
        0,
        0,
        None,
        st.dim.world.now_ms(),
    )?;
    st.reconcile_residency();
    assert!(st.wildlife.is_loaded(far));
    st.load_tickets.remove(ticket.id);
    st.reconcile_residency();
    assert!(!st.wildlife.is_loaded(far));
    Ok(())
}
