//! `replay` 的测试。

use super::*;

#[test]
fn jsonl_recording_is_deterministic_roundtrips_and_caps_ring() {
    let fill = |r: &mut ReplayRecorder| {
        r.record_input(10, 1, 16, 1200, "move", Some(json!({"dir": "fwd"})));
        r.push(
            "event",
            ReplayFrame {
                seq: 0,
                sim_tick: 12,
                frame_index: 2,
                elapsed_ms: 32,
                action: "ui.open".into(),
                args: None,
                screenshot_ref: None,
                anomaly_seqs: vec![],
            },
            300,
        );
        assert!(r.attach_anomaly(2, 7));
    };
    let (mut a, mut b) = (ReplayRecorder::new(16), ReplayRecorder::new(16));
    fill(&mut a);
    fill(&mut b);
    let text = a.to_jsonl();
    assert_eq!(text, b.to_jsonl());
    let parsed = ReplayRecorder::from_jsonl(&text).unwrap();
    assert_eq!(
        (
            parsed.len(),
            parsed[0].duration_us,
            parsed[1].frame.anomaly_seqs.as_slice()
        ),
        (2, 1200, &[7][..])
    );
    for l in text.lines() {
        assert!(serde_json::from_str::<ReplayFrame>(l).unwrap().seq >= 1);
    }
    let mut cap = ReplayRecorder::new(2);
    for i in 1..=3u64 {
        cap.record_input(i, i, i * 10, i * 100, "step", None);
    }
    assert_eq!(
        (cap.len(), cap.dropped(), cap.entries()[0].frame.seq),
        (2, 1, 2)
    );
}
