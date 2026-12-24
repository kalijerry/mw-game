//! 区块流水线诊断编码、解码和 `mw-diag/1` 文本输出测试。

use mw_optrace::chunks::{
    decode, encode, report, ChunkCapture, ChunkRecord, ChunkStage, ChunkTraffic, STALL_THRESHOLD_US,
};
use mw_optrace::text::{Header, Limits, Redactor};

fn sample_capture() -> ChunkCapture {
    let mut dropped = ChunkRecord::new([2, 0, -1], ChunkStage::Requested);
    dropped.stuck_us = STALL_THRESHOLD_US + 1_500_000;
    dropped.total_us = dropped.stuck_us;
    dropped.steps_us[ChunkStage::Requested.index()] = Some(dropped.stuck_us);

    let mut failed = ChunkRecord::new([1, 0, 1], ChunkStage::Failed);
    failed.stuck_us = 850_000;
    failed.total_us = 1_120_000;
    failed.steps_us[ChunkStage::Requested.index()] = Some(120_000);
    failed.steps_us[ChunkStage::Generating.index()] = Some(150_000);
    failed.steps_us[ChunkStage::Failed.index()] = Some(850_000);
    failed.reason = "terrain_unreadable: region 0.0.0 corrupt".into();

    let mut shown = ChunkRecord::new([0, 0, 0], ChunkStage::Shown);
    shown.total_us = 95_000;
    shown.steps_us[ChunkStage::Requested.index()] = Some(20_000);
    shown.steps_us[ChunkStage::Received.index()] = Some(5_000);
    shown.steps_us[ChunkStage::WaitLight.index()] = Some(25_000);
    shown.steps_us[ChunkStage::WaitMesh.index()] = Some(30_000);
    shown.steps_us[ChunkStage::WaitUpload.index()] = Some(15_000);

    ChunkCapture {
        center: [0, 0, 0],
        radius_h: 8,
        radius_v: 2,
        layer_y: 0,
        start_unix_ms: 1_766_530_800_000,
        span_us: 3_500_000,
        traffic: ChunkTraffic {
            asked: 12,
            received: 10,
            unreadable: 1,
            rejected: 0,
            busy: 0,
            failed: 1,
            queued: 0,
            flying: 1,
            cooling: 1,
            bytes_received: 48_210,
            slowest_us: 3_500_000,
        },
        chunks: vec![shown, dropped, failed],
    }
}

#[test]
fn round_trips_codec_and_rejects_corrupt_bytes() {
    let cap = sample_capture();
    let bytes = encode(&cap);
    let back = decode(&bytes).expect("valid mwchunks");
    assert_eq!(back, cap);
    assert!(decode(&bytes[..3]).is_err());
    assert!(decode(&bytes[..bytes.len() - 5]).is_err());
    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert!(decode(&bad_magic).is_err());
    let mut bad_ver = bytes;
    bad_ver[4] = 99;
    assert!(decode(&bad_ver).is_err());
}

#[test]
fn report_highlights_failed_and_stalled_chunks_and_supports_filter() {
    let cap = sample_capture();
    let header = Header {
        build: "test-build".into(),
        os: "macos".into(),
        remote: true,
        ..Header::default()
    };
    let text = report(&cap, header.clone(), &[]).render(&Limits::default(), &Redactor::default());
    assert!(text.starts_with("mw-diag/1 "), "{text}");
    assert!(text.contains("== summary =="), "{text}");
    assert!(text.contains("code=chunk_failed count=1"), "{text}");
    assert!(
        text.contains("code=chunk_stalled count=1 stage=requested"),
        "{text}"
    );
    assert!(
        text.contains("terrain_unreadable: region 0.0.0 corrupt"),
        "{text}"
    );
    assert!(text.contains("pos=(2,0,-1) stage=requested"), "{text}");

    let only_failed = report(&cap, header, &[("stage".into(), "failed".into())])
        .render(&Limits::default(), &Redactor::default());
    assert!(
        only_failed.contains("pos=(1,0,1) stage=failed"),
        "{only_failed}"
    );
    assert!(
        !only_failed.contains("pos=(0,0,0) stage=shown"),
        "{only_failed}"
    );
}

#[test]
fn all_eleven_stages_round_trip_codes_and_indices() {
    assert_eq!(ChunkStage::ALL.len(), 11);
    for (i, st) in ChunkStage::ALL.iter().copied().enumerate() {
        assert_eq!(st.index(), i);
        assert_eq!(ChunkStage::from_u8(i as u8), Some(st));
        assert_eq!(ChunkStage::from_code(st.code()), Some(st));
        assert!(!st.label().is_empty());
    }
    assert_eq!(ChunkStage::from_u8(99), None);
}
