//! 预言机运行时接线单元测试：时钟模式解析、证据包清单导出、回放过滤与音频拍号同步。

use super::bundle::{write_bundle, BundleInput, BundleLimits};
use super::wiring::{extract_replay_args, is_recorded_cmd, parse_clock_mode_args};
use super::*;
use crate::agent::replay::ReplayRecorder;
use crate::sfx::tap::TapBuffer;
use mw_audio::{Channel, Play, Sound, Space};
use mw_playtest::{AnomalyKind, Severity};
use std::ffi::OsString;
use std::fs;

fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn parses_clock_mode_flags_and_defaults_to_realtime() {
    assert_eq!(parse_clock_mode_args(&os(&[])), (ClockMode::Realtime, None));
    assert_eq!(
        parse_clock_mode_args(&os(&["--playtest", "--clock-mode=think-pause"])),
        (ClockMode::ThinkPause, None)
    );
    assert_eq!(
        parse_clock_mode_args(&os(&["--clock-mode", "think_pause"])),
        (ClockMode::ThinkPause, None)
    );
    assert_eq!(
        parse_clock_mode_args(&os(&["--clock-mode=realtime"])),
        (ClockMode::Realtime, None)
    );
    assert_eq!(
        parse_clock_mode_args(&os(&["--clock-mode=turbo"])),
        (ClockMode::Realtime, Some("turbo".to_string()))
    );
}

#[test]
fn effective_clock_mode_respects_config_and_forced_realtime() {
    let mut hub = OracleHub::new(8);
    assert_eq!(hub.effective_clock_mode(), ClockMode::Realtime);
    assert_eq!(hub.status_json()["clock_mode"], json!("realtime"));

    hub.set_configured_clock_mode(ClockMode::ThinkPause);
    assert_eq!(hub.effective_clock_mode(), ClockMode::ThinkPause);
    assert_eq!(hub.status_json()["clock_mode"], json!("think_pause"));

    hub.set_force_realtime(true);
    assert_eq!(hub.effective_clock_mode(), ClockMode::Realtime);
    assert_eq!(hub.status_json()["clock_mode"], json!("realtime"));

    hub.set_force_realtime(false);
    assert_eq!(hub.effective_clock_mode(), ClockMode::ThinkPause);
}

#[test]
fn recorded_cmd_filter_skips_polls_and_strips_cmd_from_args() {
    for poll in [
        "agent.state",
        "agent.ego_state",
        "agent.events",
        "agent.ui",
        "agent.inventory",
        "agent.blocks",
        "agent.find",
    ] {
        assert!(!is_recorded_cmd(poll), "poll cmd should be skipped: {poll}");
    }
    for action in [
        "agent.key",
        "agent.mouse",
        "agent.widget_act",
        "agent.look_delta",
        "agent.hold",
        "agent.command",
        "agent.think_pause",
    ] {
        assert!(
            is_recorded_cmd(action),
            "action should be recorded: {action}"
        );
    }
    assert_eq!(extract_replay_args(&json!({"cmd": "agent.save"})), None);
    assert_eq!(
        extract_replay_args(&json!({"cmd": "agent.key", "key": "W", "action": "down"})),
        Some(json!({"key": "W", "action": "down"}))
    );
}

#[test]
fn bundle_manifest_records_realtime_clock_and_writes_redacted_files() {
    let dir = std::env::temp_dir().join(format!("mw-oracle-wiring-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut replay = ReplayRecorder::new(8);
    replay.record_input(
        120,
        45,
        6000,
        320,
        "agent.hold",
        Some(json!({"action": "forward"})),
    );
    let events = [OracleEvent {
        seq: 1,
        sim_tick: 120,
        frame_index: 45,
        kind: AnomalyKind::FrameHitch,
        severity: Severity::Minor,
        summary: "frame hitch at /Users/alice/world".into(),
        detail: None,
        location: None,
    }];
    let logs = ["[t=6000ms] [info] probe: started at /Users/alice/probe".to_string()];

    let manifest = write_bundle(
        &dir,
        &BundleInput {
            session_id: "sess-realtime",
            mission_id: "playtest",
            profile: AgentProfile::Authentic,
            clock_mode: ClockMode::Realtime,
            replay: Some(&replay),
            events: &events,
            logs: &logs,
            shot_ring: None,
            extra_tokens: &[],
            limits: BundleLimits::default(),
        },
    )
    .unwrap();
    assert_eq!(manifest.clock_mode, ClockMode::Realtime);
    assert_eq!(manifest.replay_file.as_deref(), Some("replay.jsonl"));
    assert_eq!(manifest.oracle_events, vec!["oracle.jsonl"]);
    assert_eq!(manifest.logs, vec!["logs.txt"]);
    let raw_manifest: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(raw_manifest["clock_mode"], json!("realtime"));
    for file in ["oracle.jsonl", "replay.jsonl", "logs.txt"] {
        let content = fs::read_to_string(dir.join(file)).unwrap();
        assert!(!content.is_empty() && !content.contains("/Users/alice"));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn audio_tap_sync_sim_tick_matches_oracle_clock_without_frame_drift() {
    let mut tap = TapBuffer::new(16);
    tap.sync_sim_tick(420);
    // 即使多次推进帧耗时，外部同步后 sim_tick 仍保持真实游戏拍号而非自增帧数。
    tap.advance_ms(16, false);
    tap.advance_ms(16, false);
    tap.record_play(&Play {
        sound: Some(Sound::Bell),
        id: "base:bell".into(),
        key: "bell".into(),
        channel: Channel::Blocks,
        file: Some("bell.wav".into()),
        at: Some([0.0, 0.0, 0.0]),
        volume: 0.5,
        pitch: 1.0,
        space: Space::default(),
    });
    let (_, cues) = tap.cues_since(0, 10);
    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0].sim_tick, 420);

    tap.sync_sim_tick(425);
    tap.advance_ms(50, false);
    tap.record_play(&Play {
        sound: Some(Sound::Bell),
        id: "base:bell".into(),
        key: "bell".into(),
        channel: Channel::Blocks,
        file: Some("bell.wav".into()),
        at: Some([0.0, 0.0, 0.0]),
        volume: 0.5,
        pitch: 1.0,
        space: Space::default(),
    });
    let (_, cues2) = tap.cues_since(1, 10);
    assert_eq!(cues2[0].sim_tick, 425);
}
