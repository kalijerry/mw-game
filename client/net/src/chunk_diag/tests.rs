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
