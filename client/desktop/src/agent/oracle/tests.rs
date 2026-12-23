//! 旁路预言机单元测试：覆盖软锁、视觉异常、性能/日志/崩溃脱敏、证据包与扩展前缀隔离。

use super::bundle::{
    is_sensitive_key, redact_text, write_bundle, BundleInput, BundleLimits, REDACTED_TOKEN,
};
use super::softlock::{SoftlockConfig, SoftlockDetector, SoftlockSample};
use super::visual::{PixelFrame, VisualConfig, VisualDetector};
use super::*;
use crate::agent::replay::ReplayRecorder;
use crate::agent::shot_ring::ShotRing;
use mw_playtest::{AnomalyKind, Severity, CMD_PREFIX_ORACLE};
use mw_telemetry::CompositeExtension;
use std::fs;

#[test]
fn extension_registers_cleanly_under_oracle_prefix_without_action_cmds() {
    let composite = CompositeExtension::new()
        .with_extension(CMD_PREFIX_ORACLE, extension())
        .expect("oracle ext");
    assert_eq!(composite.prefixes(), vec![CMD_PREFIX_ORACLE]);
    assert!(composite
        .tools()
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["name"].as_str().unwrap().starts_with(CMD_PREFIX_ORACLE)));
    assert!(composite.handle(&json!({"cmd": "agent.state"})).is_none());
    assert_eq!(
        composite.handle(&json!({"cmd": "oracle.status"})).unwrap()["ok"],
        true
    );
}

#[test]
fn detects_all_five_softlock_subtypes() {
    let mut det = SoftlockDetector::new(SoftlockConfig {
        move_stall_ticks: 10,
        move_eps: 0.1,
        repeat_ui_limit: 3,
        loading_timeout_ms: 500,
        death_window_ms: 1000,
        death_loop_count: 3,
        mailbox_stall_ms: 400,
    });
    let mut seq = 0u64;
    let mut next = || {
        seq += 1;
        seq
    };
    let sub = |e: &OracleEvent| e.detail.as_ref().unwrap()["subtype"].clone();
    let s0 = SoftlockSample {
        sim_tick: 1,
        frame_index: 1,
        elapsed_ms: 10,
        moving: true,
        position: [1.0, 2.0, 3.0],
        location: Some([10_000_000_000, 2, 3]),
        ..Default::default()
    };
    assert!(det.observe(&s0, &mut next).is_empty());
    let mv = det.observe(
        &SoftlockSample {
            sim_tick: 11,
            frame_index: 11,
            elapsed_ms: 110,
            ..s0
        },
        &mut next,
    );
    assert_eq!(sub(&mv[0]), json!("stuck_movement"));
    assert_eq!(mv[0].location, Some([10_000_000_000, 2, 3]));
    assert!(det
        .observe_ui_action(20, 20, "save", 99, &mut next)
        .is_none());
    assert!(det
        .observe_ui_action(21, 21, "save", 99, &mut next)
        .is_none());
    let ui = det
        .observe_ui_action(22, 22, "save", 99, &mut next)
        .unwrap();
    assert_eq!(sub(&ui), json!("repeated_ui_no_op"));
    let l0 = SoftlockSample {
        sim_tick: 30,
        frame_index: 30,
        elapsed_ms: 1000,
        loading: true,
        mailbox_pending: 2,
        mailbox_drained_seq: 5,
        ..Default::default()
    };
    assert!(det.observe(&l0, &mut next).is_empty());
    let both = det.observe(
        &SoftlockSample {
            sim_tick: 31,
            frame_index: 31,
            elapsed_ms: 1600,
            ..l0
        },
        &mut next,
    );
    assert_eq!(sub(&both[0]), json!("loading_timeout"));
    assert_eq!(sub(&both[1]), json!("mailbox_stall"));
    assert!(det.observe_death(40, 40, 2000, None, &mut next).is_none());
    assert!(det.observe_death(41, 41, 2300, None, &mut next).is_none());
    let death = det.observe_death(42, 42, 2600, None, &mut next).unwrap();
    assert_eq!(sub(&death), json!("death_loop"));
}

#[test]
fn detects_black_solid_frozen_and_flicker_synthetic_frames() {
    let mut seq = 0u64;
    let mut next = || {
        seq += 1;
        seq
    };
    let f = |sim_tick, frame_index, rgba| PixelFrame {
        sim_tick,
        frame_index,
        width: 8,
        height: 8,
        rgba,
    };
    let pattern: Vec<u8> = (0u32..64)
        .flat_map(|i| {
            let v = ((i * 31) % 256) as u8;
            [v, v.wrapping_add(53), v.wrapping_add(113), 255]
        })
        .collect();
    let mut vb = VisualDetector::new(VisualConfig {
        flat_consecutive_frames: 2,
        ..Default::default()
    });
    let black = [0, 0, 0, 255].repeat(64);
    assert!(vb.inspect(&f(1, 1, &black), &mut next).1.is_empty());
    assert!(vb
        .inspect(&f(2, 2, &black), &mut next)
        .1
        .iter()
        .any(|e| e.kind == AnomalyKind::BlackScreen));
    let mut vs = VisualDetector::new(VisualConfig {
        flat_consecutive_frames: 2,
        ..Default::default()
    });
    let mag = [220, 40, 220, 255].repeat(64);
    vs.inspect(&f(1, 1, &mag), &mut next);
    assert!(vs.inspect(&f(2, 2, &mag), &mut next).1.iter().any(|e| e
        .detail
        .as_ref()
        .is_some_and(|d| d["subtype"] == "solid_color")));
    let mut vf = VisualDetector::new(VisualConfig {
        frozen_consecutive_frames: 3,
        ..Default::default()
    });
    for i in 1..=3 {
        assert!(vf.inspect(&f(10, i, &pattern), &mut next).1.is_empty());
    }
    assert!((1..=3).any(|s| vf
        .inspect(&f(10 + s, 3 + s, &pattern), &mut next)
        .1
        .iter()
        .any(|e| e.kind == AnomalyKind::FrozenFrame)));
    let mut vl = VisualDetector::new(VisualConfig {
        flicker_jump_min: 40.0,
        flicker_reversals_min: 2,
        ..Default::default()
    });
    let dark: Vec<u8> = pattern.iter().map(|c| c / 4).collect();
    let bright: Vec<u8> = pattern.iter().map(|c| c.saturating_add(160)).collect();
    assert!([&dark, &bright, &dark, &bright]
        .iter()
        .enumerate()
        .any(|(i, b)| {
            vl.inspect(&f(i as u64 + 1, i as u64 + 1, b), &mut next)
                .1
                .iter()
                .any(|e| e.kind == AnomalyKind::Flicker)
        }));
}

#[test]
fn bundle_redacts_home_and_tokens_and_enforces_limits() {
    let dir = std::env::temp_dir().join(format!("mw-oracle-bundle-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let secret = "deadbeefcafebabe";
    let mut replay = ReplayRecorder::new(8);
    replay.record_input(
        1,
        1,
        16,
        100,
        "login",
        Some(json!({"token": secret, "path": "/Users/bob/save"})),
    );
    let events = [OracleEvent {
        seq: 1,
        sim_tick: 1,
        frame_index: 1,
        kind: AnomalyKind::ErrorLog,
        severity: Severity::Major,
        summary: format!("read /home/bob/cfg failed token={secret}"),
        detail: Some(json!({"probe_token": secret, "file": "C:\\Users\\bob\\game.log"})),
        location: None,
    }];
    let mut ring = ShotRing::new(5, 1024);
    for i in 1..=4 {
        ring.push(i, i, i * 16, 1, 1, vec![i as u8; 10]);
    }
    let logs = [format!("err at /Users/bob/x with {secret}")];
    let manifest = write_bundle(
        &dir,
        &BundleInput {
            session_id: "sess/bad..01",
            mission_id: "boot-loop",
            profile: AgentProfile::Authentic,
            clock_mode: ClockMode::ThinkPause,
            replay: Some(&replay),
            events: &events,
            logs: &logs,
            shot_ring: Some(&ring),
            extra_tokens: &[secret],
            limits: BundleLimits {
                max_files: 6,
                max_total_bytes: 16 * 1024,
                max_single_file_bytes: 8 * 1024,
            },
        },
    )
    .unwrap();
    assert!(manifest.sanitized);
    assert_eq!(manifest.session_id, "sessbad01");
    assert_eq!(manifest.screenshots.len(), 2);
    for name in ["oracle.jsonl", "replay.jsonl", "logs.txt", "manifest.json"] {
        let text = fs::read_to_string(dir.join(name)).unwrap();
        assert!(
            !text.contains(secret)
                && !text.contains("/Users/bob")
                && !text.contains("/home/bob")
                && !text.contains("bob\\game.log"),
            "{name} leaked"
        );
    }
    let oracle_text = fs::read_to_string(dir.join("oracle.jsonl")).unwrap();
    assert!(oracle_text.contains("<HOME>") && oracle_text.contains(REDACTED_TOKEN));
    assert_eq!(
        redact_text(&format!("k={secret} /Users/bob/a"), &[secret]),
        format!("k={REDACTED_TOKEN} <HOME>/a")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn redacts_leftmost_quoted_spaced_escaped_keys_and_auth_headers() {
    assert!(is_sensitive_key("authorization") && is_sensitive_key("Authorization"));
    let mixed = r#"token=AAA "token" : "BBB ccc" probe_token='d e f' auth_token="g\"h" api_key=JJJ password="p w" secret='s t'"#;
    let out = redact_text(mixed, &[]);
    for leak in ["AAA", "BBB", "ccc", "d e f", "g\\\"h", "JJJ", "p w", "s t"] {
        assert!(!out.contains(leak), "leaked {leak} in {out}");
    }
    assert_eq!(redact_text(&out, &[]), out);
    let escaped = r#"{\"token\":\"esc secret\",\"password\":\"pw2\"}"#;
    let esc_out = redact_text(escaped, &[]);
    assert!(!esc_out.contains("esc secret") && !esc_out.contains("pw2"));
    assert_eq!(
        esc_out,
        format!(r#"{{\"token\":\"{REDACTED_TOKEN}\",\"password\":\"{REDACTED_TOKEN}\"}}"#)
    );
    let auth = "Authorization: Basic dXNlcjpwYXNz; Bearer tok_xyz";
    let auth_out = redact_text(auth, &[]);
    assert_eq!(
        auth_out,
        format!("Authorization: Basic {REDACTED_TOKEN}; Bearer {REDACTED_TOKEN}")
    );
    assert_eq!(redact_text(&auth_out, &[]), auth_out);
    let json_auth = redact_json(&json!({"authorization": "Bearer abc123", "ok": true}), &[]);
    assert_eq!(
        json_auth,
        json!({"authorization": REDACTED_TOKEN, "ok": true})
    );
}
