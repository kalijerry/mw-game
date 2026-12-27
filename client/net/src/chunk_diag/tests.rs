//! `ChunkDiag` 单元测试：丢包停留在请求态、装不上带原因、固定容量优先保留失败、未开开销。

use super::*;

#[test]
fn dropped_request_and_failed_chunk_are_visible_with_reason_and_duration() {
    let diag = ChunkDiag::new();
    assert!(!diag.is_enabled());
    diag.mark(ChunkPos::new(0, 0, 0), ChunkStage::Requested);
    assert!(diag
        .snapshot(ChunkPos::new(0, 0, 0), 8, 2)
        .chunks
        .is_empty());

    diag.set_enabled(true);
    let dropped = ChunkPos::new(3, 0, -2);
    let bad = ChunkPos::new(1, 0, 4);
    diag.mark(dropped, ChunkStage::Requested);
    diag.mark(bad, ChunkStage::Requested);
    std::thread::sleep(std::time::Duration::from_millis(2));
    diag.mark_failed(bad, "terrain_unreadable: region 0.0.0 corrupt");

    let cap = diag.snapshot(ChunkPos::new(0, 0, 0), 8, 2);
    let r_dropped = cap.record_at([3, 0, -2]);
    assert_eq!(r_dropped.stage, ChunkStage::Requested);
    assert!(r_dropped.stuck_us >= 1_000);
    assert!(r_dropped.reason.is_empty());

    let r_bad = cap.record_at([1, 0, 4]);
    assert_eq!(r_bad.stage, ChunkStage::Failed);
    assert!(r_bad.reason.contains("region 0.0.0 corrupt"));
    assert!(r_bad.steps_us[ChunkStage::Requested.index()].is_some());

    let missing = cap.record_at([7, 0, 7]);
    assert_eq!(missing.stage, ChunkStage::Unrequested);
}

#[test]
fn caps_tracked_entries_and_prefers_keeping_failed_chunks() {
    let diag = ChunkDiag::new();
    diag.set_enabled(true);
    let bad = ChunkPos::new(999, 0, 999);
    diag.mark_failed(bad, "decode_failed");
    for i in 0..(MAX_TRACKED as i64 + 64) {
        diag.mark(ChunkPos::new(i, 0, 0), ChunkStage::Shown);
    }
    let cap = diag.snapshot(ChunkPos::new(0, 0, 0), 16, 4);
    assert_eq!(cap.chunks.len(), MAX_TRACKED);
    assert_eq!(cap.record_at([999, 0, 999]).stage, ChunkStage::Failed);
}

#[test]
fn disabled_overhead_is_negligible_at_full_view_distance() {
    let diag = ChunkDiag::new();
    let positions: Vec<ChunkPos> = (-16..=16)
        .flat_map(|x| (-16..=16).map(move |z| ChunkPos::new(x, 0, z)))
        .collect();
    let start = Instant::now();
    for _ in 0..100 {
        diag.mark_batch(&positions, ChunkStage::Requested);
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_millis() < 50,
        "disabled overhead too high: {elapsed:?}"
    );
}

#[test]
fn received_to_shown_clears_problem_snapshot_and_remove_drops_entry() {
    let diag = ChunkDiag::new();
    diag.set_enabled(true);
    diag.set_radii(24, 6);
    let shown = ChunkPos::new(1, 0, 1);
    let removed = ChunkPos::new(2, 0, 2);
    diag.mark(shown, ChunkStage::Received);
    diag.mark(removed, ChunkStage::Received);
    std::thread::sleep(std::time::Duration::from_millis(2));
    assert_eq!(diag.problem_snapshot(1_000).chunks.len(), 2);

    diag.apply_updates(&[(shown, Some(ChunkStage::Shown)), (removed, None)]);
    let probs = diag.problem_snapshot(1_000);
    assert!(probs.chunks.is_empty());
    assert_eq!((probs.radius_h, probs.radius_v), (24, 6));

    let cur = diag.snapshot_current();
    assert_eq!((cur.radius_h, cur.radius_v), (24, 6));
    assert_eq!(cur.record_at([1, 0, 1]).stage, ChunkStage::Shown);
    assert_eq!(cur.record_at([2, 0, 2]).stage, ChunkStage::Unrequested);
}

#[test]
fn eviction_prefers_shown_before_active_and_keeps_failed_in_o1() {
    let diag = ChunkDiag::new();
    diag.set_enabled(true);
    let active = ChunkPos::new(100, 0, 100);
    let failed = ChunkPos::new(200, 0, 200);
    diag.mark(active, ChunkStage::WaitMesh);
    diag.mark_failed(failed, "terrain_unreadable");
    let start = Instant::now();
    for i in 0..(MAX_TRACKED as i64 * 3) {
        diag.mark(ChunkPos::new(i, 0, 0), ChunkStage::Shown);
    }
    let elapsed = start.elapsed();
    let cap = diag.snapshot_current();
    assert_eq!(cap.chunks.len(), MAX_TRACKED);
    assert_eq!(cap.record_at([100, 0, 100]).stage, ChunkStage::WaitMesh);
    assert_eq!(cap.record_at([200, 0, 200]).stage, ChunkStage::Failed);
    assert!(
        elapsed.as_millis() < 2000,
        "O(1) eviction took too long: {elapsed:?}"
    );
}

#[test]
fn center_set_before_enabling_is_kept() {
    let diag = ChunkDiag::new();
    let here = ChunkPos::new(-6, 4, 8);
    diag.set_center(here);
    diag.set_enabled(true);
    assert_eq!(diag.center(), here);
}

#[test]
fn current_snapshot_uses_live_counters_even_before_the_first_record() {
    use mw_network::RequestError;
    let flow = Arc::new(crate::flow::ChunkFlow::default());
    let diag = ChunkDiag::for_session(flow.clone(), Arc::default());
    diag.set_enabled(true);
    flow.asked(16);
    for error in [
        None,
        Some(Some(RequestError::TerrainUnreadable)),
        Some(Some(RequestError::Busy)),
        Some(Some(RequestError::Rejected)),
        Some(None),
    ] {
        flow.answered(error);
    }
    flow.pending(4, 11, 3);
    let cap = diag.snapshot_current();
    assert!(cap.chunks.is_empty());
    assert_eq!(
        cap.traffic,
        ChunkTraffic {
            asked: 16,
            received: 1,
            unreadable: 1,
            busy: 1,
            rejected: 1,
            failed: 1,
            queued: 4,
            flying: 11,
            cooling: 3,
            ..Default::default()
        }
    );
    flow.entered();
    flow.pending(0, 0, 0);
    assert_eq!(diag.snapshot_current().traffic, ChunkTraffic::default());
}

#[test]
fn disabled_marks_skip_formatting_and_all_storage() {
    #[derive(Debug)]
    struct Unprintable;
    impl std::fmt::Display for Unprintable {
        fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            panic!("关闭打点时不应生成原因文本")
        }
    }
    let pos = ChunkPos::new(0, 0, 0);
    let diag = ChunkDiag::new();
    diag.set_enabled(true);
    diag.mark(pos, ChunkStage::Requested);
    diag.set_enabled(false);
    diag.mark_error(pos, &anyhow::Error::msg(Unprintable));
    diag.mark(pos, ChunkStage::Received);
    diag.mark_batch(&[pos], ChunkStage::Requested);
    diag.mark_failed(pos, "未开启");
    diag.remove(pos);
    diag.remove_batch(&[pos]);
    diag.apply_updates(&[(pos, Some(ChunkStage::Shown))]);
    let inner = diag.inner.lock().unwrap();
    assert!(inner.entries.is_empty() && inner.pending.is_empty());
}

#[test]
fn only_actual_downloads_start_a_request_and_retries_can_recover() {
    let diag = ChunkDiag::new();
    diag.set_enabled(true);
    let pos = ChunkPos::new(1, 0, 0);
    let deferred = [(pos, Some(ChunkStage::Requested))];
    diag.apply_updates(&deferred);
    assert!(diag.snapshot_current().chunks.is_empty());
    diag.mark_failed(pos, "暂时读不出");
    diag.apply_updates(&deferred);
    let sample = || diag.snapshot_current().record_at([1, 0, 0]);
    assert_eq!(sample().stage, ChunkStage::Failed);
    diag.mark_batch(&[pos], ChunkStage::Requested);
    assert_eq!(sample().stage, ChunkStage::Requested);
    diag.mark(pos, ChunkStage::Received);
    assert!(sample().reason.is_empty());
    diag.apply_updates(&[(pos, Some(ChunkStage::Shown))]);
    diag.mark_batch(&[pos], ChunkStage::Requested);
    diag.mark(pos, ChunkStage::Received);
    assert_eq!(sample().stage, ChunkStage::Shown);
    diag.apply_updates(&[(pos, None)]);
    diag.mark_batch(&[pos], ChunkStage::Requested);
    assert_eq!(sample().stage, ChunkStage::Requested);
}
