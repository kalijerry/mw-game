//! `probe::text` 单元测试：验证 `mw-diag/1` 文件头、无数据提示及大量超时区块不挤掉帧与热点。

use super::*;
use mw_net::optrace::chunks::ChunkStage;
use mw_world::ChunkPos;

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn the_text_leads_with_a_versioned_header_and_says_when_there_is_no_data() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let hub = Telemetry::new(16, 16);
    hub.set_extra("version", "0.1.0 dev");
    let empty = write(&hub);
    assert!(
        empty.starts_with("mw-diag/1 build=\"0.1.0 dev\" "),
        "{empty}"
    );
    assert!(empty.contains("no_data"), "{empty}");
    // 第一次只是起点。
    hub.frame(0);
    hub.add_span("update", 2_000);
    hub.frame(0);
    let full = write(&hub);
    assert!(full.contains("span name=update avg=2.00ms"), "{full}");
    assert!(full.lines().count() <= 200 && full.len() <= 16 * 1024);
    assert!(!full.contains("no_chunks_loaded"), "{full}");
    hub.gauge("world.chunks_loaded", 0.0);
    let stats = mw_net::ChunkStats {
        asked: 7,
        unreadable_reason: Some("读不出（区域 0.0.0）".into()),
        ..Default::default()
    };
    chunk_gauges(&hub, &stats);
    let void = write(&hub);
    let at = |code: &str| void.find(code).unwrap_or(usize::MAX);
    assert!(at("no_chunks_loaded") < at("frames_ok"), "{void}");
    assert!(void.contains("chunks.asked"), "{void}");
    assert!(void.contains("chunk_error"), "{void}");
}

#[test]
fn many_failed_chunks_keep_frames_hotspots_alerts_and_real_radii() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let hub = Telemetry::new(16, 16);
    hub.set_extra("version", "0.2.0 test");
    hub.frame(0);
    const SPANS: [&str; 10] = [
        "step_0", "step_1", "step_2", "step_3", "step_4", "step_5", "step_6", "step_7", "step_8",
        "step_9",
    ];
    for (i, name) in SPANS.into_iter().enumerate() {
        hub.add_span(name, 1_000 + i as u64 * 100);
    }
    hub.frame(0);

    let diag = Arc::new(mw_net::ChunkDiag::new());
    diag.set_enabled(true);
    diag.set_center(ChunkPos::new(10, 2, -5));
    diag.set_radii(24, 6);
    for i in 0..240_i64 {
        diag.mark_failed(ChunkPos::new(i, 0, 0), "decode_failed");
    }
    diag.mark(ChunkPos::new(1, 1, 1), ChunkStage::Shown);

    // 通过 CHUNKS 全局槽挂接时先保存，测试结束释放，避免串扰其他用例。
    attach_chunks(Some(&diag));
    hub.gauge("chunks.asked", 999.0);
    let text = write(&hub);
    let bundle = super::super::bundle::build_bundle(false, false);
    attach_chunks(None);
    let decoded = mw_net::optrace::chunks::decode(&bundle.chunks_bytes).unwrap();
    assert_eq!(decoded.chunks.len(), 241);
    assert_eq!(decoded.center, [10, 2, -5]);
    assert!(text.contains("shown=1 asked=0"), "{text}");

    assert!(text.contains("radius_h=24 radius_v=6"), "{text}");
    assert!(text.contains("tracked=241 shown=1"), "{text}");
    assert!(text.contains("== frames =="), "{text}");
    assert!(text.contains("== hotspots =="), "{text}");
    assert!(text.contains("== alerts =="), "{text}");
    assert!(
        text.lines().count() <= 200,
        "lines={}",
        text.lines().count()
    );
    assert!(text.len() <= 16 * 1024, "bytes={}", text.len());
}
