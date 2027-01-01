//! Cross-module wiring integration tests for `mw-playtest`.

use mw_coord::Coord;
use mw_playtest::{
    command_owner_role, dedup_fingerprint, validate_non_overlapping_prefixes, AgentProfile,
    AnomalyKind, AudioCue, ClockMode, DragButton, DragOp, EgocentricState, EvidenceManifest,
    FeedbackReport, Finding, FindingCategory, HoldInput, LookDelta, McpRole, MissionSpec,
    OracleEvent, PersonaSpec, ReplayFrame, Severity, TokenBudget, ToolPolicy, UiNode, WidgetAction,
    WidgetActionKind, CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES, CMD_PREFIX_AGENT, CMD_PREFIX_AUDIO,
    CMD_PREFIX_ORACLE, COMMAND_PREFIXES,
};
use serde_json::json;

fn rt<T: serde::Serialize + serde::de::DeserializeOwned>(v: &T) -> T {
    serde_json::from_str(&serde_json::to_string(v).unwrap()).unwrap()
}

fn mission(clock_mode: ClockMode, mp: bool, perf: bool) -> MissionSpec {
    serde_json::from_value(json!({
        "id": "wiring-mission", "title": "Wiring", "goal": "Verify coordination",
        "clock_mode": clock_mode, "multiplayer": mp, "perf_sensitive": perf,
        "seed": 7_700_000_001_u64, "checkpoints": ["spawn", "save"],
    }))
    .unwrap()
}

fn finding(cat: FindingCategory, sev: Severity, title: &str, comp: &str) -> Finding {
    Finding {
        fingerprint: dedup_fingerprint(cat, title, comp),
        category: cat,
        severity: sev,
        title: title.into(),
        summary: format!("summary for {title}"),
        repro_steps: vec!["step 1".into()],
        evidence_refs: vec!["oracle.jsonl#1".into()],
        location: None,
    }
}

#[test]
fn mission_profile_coordinates_policy_clock_and_manifest() {
    let mp = mission(ClockMode::ThinkPause, true, false);
    let perf = mission(ClockMode::ThinkPause, false, true);
    let solo = mission(ClockMode::ThinkPause, false, false);
    assert_eq!(mp.effective_clock_mode(), ClockMode::Realtime);
    assert_eq!(perf.effective_clock_mode(), ClockMode::Realtime);
    assert_eq!(solo.effective_clock_mode(), ClockMode::ThinkPause);

    let min: MissionSpec =
        serde_json::from_value(json!({"id":"m","title":"t","goal":"g"})).unwrap();
    assert_eq!(min.profile, AgentProfile::Authentic);
    assert_eq!(min.clock_mode, ClockMode::Realtime);
    assert_eq!(min.budget, TokenBudget::default());

    let player = ToolPolicy::for_role(McpRole::Player, mp.profile);
    let oracle = ToolPolicy::for_role(McpRole::Oracle, mp.profile);
    assert_eq!((player.profile, oracle.profile), (mp.profile, mp.profile));
    assert!(player.is_allowed(CMD_AUDIO_CUES) && !player.is_allowed(CMD_AUDIO_ANOMALIES));
    assert!(oracle.is_allowed(CMD_AUDIO_ANOMALIES));

    let manifest: EvidenceManifest = serde_json::from_value(json!({
        "schema_version": 1, "session_id": "sess-wiring", "mission_id": mp.id,
        "profile": mp.profile, "clock_mode": mp.effective_clock_mode(),
        "replay_file": "replay.jsonl", "screenshots": ["frames/0001.png"],
        "oracle_events": ["oracle.jsonl"], "logs": ["session.log"],
        "sanitized": true, "total_frames": 4, "total_anomalies": 1
    }))
    .unwrap();
    assert_eq!(rt(&manifest), manifest);
}

#[test]
fn policy_precedence_and_invalid_input_rejection() {
    assert!(validate_non_overlapping_prefixes(&COMMAND_PREFIXES).is_ok());
    for bad in [
        &["agent.\t"][..],
        &["agent.\n"],
        &[""],
        &["audio.", "audio.cues"],
        &["audio.cues", "audio."],
        &[CMD_PREFIX_AGENT, CMD_PREFIX_AGENT],
    ] {
        assert!(validate_non_overlapping_prefixes(bad).is_err(), "{bad:?}");
    }

    assert_eq!(
        AgentProfile::parse("  AUTHENTIC "),
        Some(AgentProfile::Authentic)
    );
    assert_eq!(AgentProfile::parse("Dev"), Some(AgentProfile::Dev));
    assert_eq!(AgentProfile::parse(""), None);
    assert_eq!(AgentProfile::Authentic.to_string(), "authentic");
    assert_eq!(McpRole::parse(" ORACLE\n"), Some(McpRole::Oracle));
    assert_eq!(McpRole::parse("spectator"), None);
    assert_eq!(McpRole::Oracle.to_string(), "oracle");

    let mut player = ToolPolicy::for_role(McpRole::Player, AgentProfile::Authentic);
    assert!(player.check_command("").is_err() && player.allow_command("").is_err());
    assert!(player.allow_command(CMD_AUDIO_ANOMALIES).is_err());
    assert!(player.allow_command("oracle.events").is_err());
    assert!(player.is_role_forbidden(CMD_AUDIO_ANOMALIES));
    assert!(player.is_role_forbidden("oracle.replay"));

    player.allow_command("agent.look").unwrap();
    assert!(player.is_allowed("agent.look"));
    player.deny_command("agent.look");
    assert!(!player.is_allowed("agent.look"));

    let mut dev = ToolPolicy::for_role(McpRole::Dev, AgentProfile::Dev);
    assert!(!dev.is_role_forbidden(CMD_AUDIO_ANOMALIES));
    assert!(!dev.is_role_forbidden("oracle.events"));
    dev.denied_prefixes.insert(CMD_PREFIX_ORACLE.into());
    assert!(!dev.is_allowed("oracle.events") && dev.is_allowed("agent.look"));
    dev.deny_command("audio.debug");
    assert!(!dev.is_allowed("audio.debug") && dev.is_allowed(CMD_AUDIO_CUES));

    let deny_all = ToolPolicy::deny_all(McpRole::Dev, AgentProfile::Dev);
    assert!(!deny_all.is_allowed("agent.look") && !deny_all.is_allowed(CMD_AUDIO_CUES));

    assert_eq!(command_owner_role(CMD_AUDIO_CUES), Some(McpRole::Player));
    assert_eq!(
        command_owner_role(CMD_AUDIO_ANOMALIES),
        Some(McpRole::Oracle)
    );
    assert_eq!(
        command_owner_role(&format!("{CMD_PREFIX_ORACLE}diff")),
        Some(McpRole::Oracle)
    );
    assert_eq!(
        command_owner_role(&format!("{CMD_PREFIX_AGENT}hold")),
        Some(McpRole::Player)
    );
    assert_eq!(
        command_owner_role(&format!("{CMD_PREFIX_AUDIO}mixer")),
        Some(McpRole::Dev)
    );
    assert_eq!(command_owner_role("custom.tool"), None);
}

#[test]
fn ui_tree_actions_hold_input_and_look_delta_bounds() {
    let root: UiNode = serde_json::from_value(json!({
        "id": "inv.panel", "role": "panel", "source": "composite", "label": "Inventory",
        "focused": true, "actions": ["scroll"],
        "children": [
            {"id":"slot.a","role":"slot","source":"mw_ui","label":"A","bounds":{"x":10,"y":20,"w":32,"h":32}},
            {"id":"slot.b","role":"slot","source":"egui_access_kit","label":"B","value":"4","checked":false,"actions":["click"]}
        ]
    }))
    .unwrap();
    assert!(root.children[0].enabled && !root.children[0].focused);
    let back = rt(&root);
    assert_eq!(back.children.len(), 2);

    let action = WidgetAction {
        target_id: back.children[1].id.clone(),
        kind: WidgetActionKind::Scroll,
        text: None,
        value: None,
        scroll_delta: Some([0.0, -12.0]),
    };
    assert_eq!(rt(&action), action);

    let drag = DragOp {
        from_id: back.children[0].id.clone(),
        to_id: back.children[1].id.clone(),
        from_pos: Some([26.0, 36.0]),
        to_pos: Some([80.0, 36.0]),
        count: Some(2),
        duration_ms: 150,
        button: DragButton::Secondary,
    };
    assert_eq!(rt(&drag), drag);

    let hold_def: HoldInput =
        serde_json::from_value(json!({"action":"forward","duration_ms":250})).unwrap();
    assert!(hold_def.release);
    let hold_kept: HoldInput =
        serde_json::from_value(json!({"action":"crouch","duration_ms":100,"release":false}))
            .unwrap();
    assert!(!hold_kept.release);

    let look = LookDelta {
        dyaw_deg: 120.0,
        dpitch_deg: -95.0,
        max_speed_deg_per_sec: Some(60.0),
        duration_ms: 500,
    };
    let zero = look.clamped(-10.0);
    assert_eq!((zero.dyaw_deg, zero.dpitch_deg), (0.0, 0.0));
    let cap = look.clamped(30.0);
    assert_eq!((cap.dyaw_deg, cap.dpitch_deg), (30.0, -30.0));
    assert_eq!(
        (cap.max_speed_deg_per_sec, cap.duration_ms),
        (Some(60.0), 500)
    );
}

#[test]
fn large_coord_pipeline_and_dedup_determinism() {
    let (far_x, far_z): (Coord, Coord) = (12_345_678_901, -9_876_543_210);
    let target: [Coord; 3] = [far_x + 3, 64, far_z];
    let state: EgocentricState = serde_json::from_value(json!({
        "sim_tick": 1200, "position": [far_x as f64 + 0.5, 64.0, far_z as f64 + 0.5],
        "block_pos": [far_x, 64, far_z], "yaw_deg": 45.0, "pitch_deg": -10.0, "grounded": true,
        "crosshair": {"block_pos": target, "face": [-1, 0, 0], "distance": 3.0, "block_id": "base:panel", "in_reach": true},
        "hotbar_slot": 2, "pointer_locked": true
    }))
    .unwrap();
    let event = OracleEvent {
        seq: 7,
        sim_tick: state.sim_tick,
        frame_index: 600,
        kind: AnomalyKind::OutOfBounds,
        severity: Severity::Blocker,
        summary: "far coordinate probe".into(),
        detail: Some(json!({"axis": "x"})),
        location: state.crosshair.as_ref().map(|c| c.block_pos),
    };
    let frame = ReplayFrame {
        seq: 1,
        sim_tick: event.sim_tick,
        frame_index: event.frame_index,
        elapsed_ms: 20_000,
        action: "agent.hold".into(),
        args: None,
        screenshot_ref: Some("frames/0600.png".into()),
        anomaly_seqs: vec![event.seq],
    };
    assert_eq!(rt(&frame).anomaly_seqs, vec![7]);
    assert!(Severity::Blocker < Severity::Major && Severity::Major < Severity::Minor);
    assert!(Severity::Minor < Severity::Nit);

    let fp_a = dedup_fingerprint(FindingCategory::Ux, "Panel\t Clip\nTest", "UI.Panel");
    let fp_b = dedup_fingerprint(FindingCategory::Ux, "  panel   clip test ", "ui.panel");
    assert_eq!(fp_a, fp_b);
    assert!(fp_a.len() == 19 && fp_a.starts_with("pt-"));
    assert_ne!(
        fp_a,
        dedup_fingerprint(FindingCategory::Bug, "panel clip test", "ui.panel")
    );

    use {FindingCategory as Fc, Severity as Sv};
    let mut first = finding(Fc::Ux, Sv::Major, "Panel  Clip Test", "UI.Panel");
    first.location = event.location;
    let dup = finding(Fc::Ux, Sv::Blocker, "panel clip test", "ui.panel");
    let audio = finding(Fc::Audio, Sv::Minor, "Quiet cue", "sfx.step");
    let mut report: FeedbackReport = serde_json::from_value(json!({
        "schema_version": 1, "mission_id": "wiring-mission", "persona_id": "tester",
        "profile": "authentic", "clock_mode": "realtime", "completed": false,
        "summary": "found coordinate issue", "findings": [first, dup, audio],
        "steps_taken": 12, "sim_ticks_elapsed": state.sim_tick,
        "evidence_manifest": "manifest.json"
    }))
    .unwrap();
    report.deduplicate_findings();
    assert_eq!(report.findings.len(), 2);
    assert_eq!(report.findings[0].severity, Severity::Major);
    assert_eq!(rt(&report).findings[0].location, Some(target));
    let empty = FeedbackReport {
        findings: vec![],
        ..report
    };
    let empty_json = serde_json::to_string(&empty).unwrap();
    assert!(!empty_json.contains("\"findings\""));
}

#[test]
fn budget_persona_and_audio_cue_contracts() {
    let b = TokenBudget::default();
    assert!(!b.is_exhausted(0, 0, 0, 0));
    assert!(b.is_exhausted(b.max_input_tokens, 0, 0, 0));
    assert!(b.is_exhausted(0, b.max_output_tokens, 0, 0));
    assert!(b.is_exhausted(0, 0, b.max_steps, 0));
    assert!(b.is_exhausted(0, 0, 0, b.max_elapsed_secs));

    let p: PersonaSpec = serde_json::from_value(json!({
        "id": "p1", "name": "Explorer", "experience_level": "novice", "play_style": "methodical"
    }))
    .unwrap();
    assert!(!p.prefers_audio_cues && !p.prefers_keyboard_only && p.focus_areas.is_empty());

    let cue: AudioCue = serde_json::from_value(json!({
        "seq": 3, "sim_tick": 90, "cue_id": "amb.wind", "channel": "ambience",
        "azimuth_deg": 180.0, "distance_band": "far", "gain": 0.25, "dropped": true
    }))
    .unwrap();
    assert_eq!(rt(&cue), cue);
}
