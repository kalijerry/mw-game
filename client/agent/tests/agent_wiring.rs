//! Pure-CPU integration tests for `mw-agent` public module wiring,
//! parameter validation, 64-bit `Coord` boundaries, and replay determinism.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use mw_agent::args::{Args, PackMode};
use mw_agent::dispatch::is_agent_cmd;
use mw_agent::events::EventLog;
use mw_agent::profile::{
    check_request, tool_policy, AUTHENTIC_ALLOWED_COMMANDS, AUTHENTIC_DENIED_COMMANDS,
};
use mw_agent::query::{err, parse_cell};
use mw_agent::remote_args::{
    resolve_addr, validate_args, ClockMode, NetTransport, RemoteArgs, DEFAULT_REMOTE_PORT,
};
use mw_agent::replay::{digest_jsonl, sanitize_args, sim_tick_from_ms, ReplayRecorder, DT_MS};
use mw_agent::window::OpenWindow;
use mw_agent::{tool_schemas, tool_schemas_for, AgentProfile, OpenOptions, HOST_FRAME_INTERVAL};
use mw_net::Mode as NetMode;
use mw_world::{BlockPos, Coord};
use serde_json::{json, Value};

#[test]
fn event_log_fifo_overflow_tracks_dropped_and_since_filters_monotonically() {
    let mut log = EventLog::new();
    assert_eq!(log.last_seq(), 0);
    assert_eq!(log.dropped(), 0);
    assert!(log.since(0).is_empty());

    let total: u64 = 520;
    for i in 1..=total {
        log.push(i * DT_MS, "notice", format!("ev-{i}"));
    }

    assert_eq!(log.last_seq(), total);
    assert_eq!(log.dropped(), 8);

    let all = log.since(0);
    assert_eq!(all.len(), 512);
    assert_eq!(all.first().unwrap().seq, 9);
    assert_eq!(all.last().unwrap().seq, 520);
    assert_eq!(
        all.first().unwrap().to_json(),
        json!({"seq": 9, "t_ms": 9 * DT_MS, "kind": "notice", "text": "ev-9"})
    );

    let tail = log.since(515);
    let seqs: Vec<u64> = tail.iter().map(|e| e.seq).collect();
    assert_eq!(seqs, vec![516, 517, 518, 519, 520]);
    assert!(log.since(total).is_empty());
    assert!(log.since(u64::MAX).is_empty());
}

#[test]
fn parse_cell_accepts_full_i64_coord_range_and_rejects_malformed_shapes() {
    let far: Coord = 1_i64 << 42;
    assert_eq!(
        parse_cell(&json!([Coord::MIN, 0, Coord::MAX])),
        Some([Coord::MIN, 0, Coord::MAX])
    );
    assert_eq!(parse_cell(&json!([far, -far, 42])), Some([far, -far, 42]));

    for bad in [
        json!([]),
        json!([1, 2]),
        json!([1, 2, 3, 4]),
        json!([1.5, 2, 3]),
        json!(["1", 2, 3]),
        json!([null, 2, 3]),
        json!([u64::MAX, 0, 0]),
        json!({"x": 1, "y": 2, "z": 3}),
    ] {
        assert_eq!(parse_cell(&bad), None, "expected None for {bad}");
    }

    assert_eq!(err("boom"), json!({"ok": false, "error": "boom"}));
}

#[test]
fn remote_args_debug_redacts_secrets_and_modes_map_cleanly() {
    assert_eq!(DEFAULT_REMOTE_PORT, 28080);

    assert_eq!(ClockMode::parse("  REALTIME "), Some(ClockMode::Realtime));
    assert_eq!(ClockMode::parse("think_pause"), Some(ClockMode::ThinkPause));
    assert_eq!(ClockMode::parse("think-pause"), Some(ClockMode::ThinkPause));
    assert_eq!(ClockMode::parse("paused"), None);
    assert_eq!(ClockMode::ThinkPause.as_str(), "think_pause");
    assert_eq!(ClockMode::Realtime.as_str(), "realtime");

    assert_eq!(NetTransport::parse("AUTO"), Some(NetTransport::Auto));
    assert_eq!(NetTransport::parse(" quic "), Some(NetTransport::Quic));
    assert_eq!(NetTransport::parse("tcp"), Some(NetTransport::Tcp));
    assert_eq!(NetTransport::parse("ws"), None);
    assert_eq!(NetTransport::Auto.to_net_mode(), NetMode::Auto);
    assert_eq!(NetTransport::Quic.to_net_mode(), NetMode::Quic);
    assert_eq!(NetTransport::Tcp.to_net_mode(), NetMode::Tcp);

    let mut r = RemoteArgs::new("127.0.0.1:28080");
    r.user = Some("player1".to_owned());
    r.password = Some("top-secret-pass".to_owned());
    r.invite = Some("invite-secret-code".to_owned());
    let dbg = format!("{r:?}");
    assert!(dbg.contains("player1"), "{dbg}");
    assert!(dbg.contains("[REDACTED]"), "{dbg}");
    assert!(!dbg.contains("top-secret-pass"), "{dbg}");
    assert!(!dbg.contains("invite-secret-code"), "{dbg}");
}

#[test]
fn remote_args_validate_enforces_local_clock_and_remote_exclusions() {
    let mut local = Args::default();
    assert!(validate_args(&mut local, Some(ClockMode::Realtime)).is_ok());
    assert_eq!(local.clock_mode, ClockMode::Realtime);

    let mut bad_connect = Args {
        remote: Some(RemoteArgs::new("   ")),
        ..Default::default()
    };
    assert!(validate_args(&mut bad_connect, None).is_err());

    let mut bad_pin = Args::default();
    let mut r = RemoteArgs::new("127.0.0.1:28080");
    r.user = Some("a".to_owned());
    r.server_pin = Some("  ".to_owned());
    bad_pin.remote = Some(r);
    assert!(validate_args(&mut bad_pin, None).is_err());

    let mut r = RemoteArgs::new("127.0.0.1:28080");
    r.user = Some("a".to_owned());
    let mut bad_creative = Args {
        creative: true,
        remote: Some(r),
        ..Default::default()
    };
    assert!(validate_args(&mut bad_creative, None).is_err());

    let mut bad_invite = Args::default();
    let mut r = RemoteArgs::new("127.0.0.1:28080");
    r.user = Some("a".to_owned());
    r.invite = Some("code".to_owned());
    bad_invite.remote = Some(r);
    assert!(validate_args(&mut bad_invite, None).is_err());

    let mut blank_user = Args::default();
    let mut r = RemoteArgs::new("127.0.0.1:28080");
    r.user = Some("   ".to_owned());
    blank_user.remote = Some(r);
    assert!(validate_args(&mut blank_user, None).is_err());

    let mut empty_ticket = Args::default();
    let mut r = RemoteArgs::new("127.0.0.1:28080");
    r.ticket_file = Some(std::path::PathBuf::new());
    empty_ticket.remote = Some(r);
    assert!(validate_args(&mut empty_ticket, None).is_err());
}

#[test]
fn resolve_addr_handles_explicit_port_default_port_and_empty_input() {
    assert_eq!(
        resolve_addr("127.0.0.1:9999").unwrap(),
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 9999)
    );
    assert_eq!(
        resolve_addr("127.0.0.1").unwrap(),
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), DEFAULT_REMOTE_PORT)
    );
    assert_eq!(
        resolve_addr("[::1]:12345").unwrap(),
        SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 12345)
    );
    assert!(resolve_addr("").is_err());
    assert!(resolve_addr("   ").is_err());
}

#[test]
fn open_window_screen_names_match_all_variants_with_high_coords() {
    let high = BlockPos::new(Coord::MAX, 0, Coord::MIN);
    let cases = [
        (OpenWindow::Chest(high), "chest"),
        (OpenWindow::Furnace(high), "furnace"),
        (OpenWindow::Bench, "workbench"),
        (OpenWindow::Machine(high), "machine"),
        (OpenWindow::Vault(high), "vault"),
        (OpenWindow::Tank(high), "tank"),
        (OpenWindow::Sorter(high), "sorter"),
    ];
    for (win, expected) in cases {
        assert_eq!(win.screen_name(), expected);
        assert_eq!(win.clone(), win);
    }
}

#[test]
fn tool_schemas_are_unique_and_consistent_across_profiles_and_dispatch() {
    let dev_all = tool_schemas();
    assert_eq!(dev_all, tool_schemas_for(AgentProfile::Dev));
    let dev_list = dev_all.as_array().expect("tool_schemas returns array");

    let mut names = HashSet::new();
    for entry in dev_list {
        let name = entry.get("name").and_then(Value::as_str).unwrap();
        assert!(names.insert(name.to_owned()), "duplicate schema: {name}");
        assert!(is_agent_cmd(name), "schema not in is_agent_cmd: {name}");
        assert!(!entry["title"].as_str().unwrap_or_default().is_empty());
        assert!(!entry["description"].as_str().unwrap_or_default().is_empty());
        assert!(entry["inputSchema"].is_object());
    }
    assert!(!is_agent_cmd("agent.nonexistent"));

    let auth_val = tool_schemas_for(AgentProfile::Authentic);
    let auth_list = auth_val.as_array().expect("authentic schemas array");
    let auth_names: HashSet<&str> = auth_list
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    for denied in AUTHENTIC_DENIED_COMMANDS {
        assert!(!auth_names.contains(denied), "authentic leaked {denied}");
    }
    for allowed in AUTHENTIC_ALLOWED_COMMANDS {
        assert!(auth_names.contains(allowed), "authentic missing {allowed}");
    }

    let look = auth_list
        .iter()
        .find(|e| e["name"] == "agent.look")
        .expect("agent.look present in authentic");
    assert!(look.pointer("/inputSchema/properties/at").is_none());

    let auth_policy = tool_policy(AgentProfile::Authentic);
    assert!(check_request(&auth_policy, &json!({})).is_err());
    assert!(check_request(&auth_policy, &json!({"cmd": 123})).is_err());
}

#[test]
fn replay_recorder_and_digest_jsonl_are_deterministic_and_cover_path_prefixes() {
    let mut rec = ReplayRecorder::in_memory();
    assert_eq!(rec.frames(), 0);
    assert!(rec.path().is_none());

    let far_ms = DT_MS * 1_000_000_003;
    assert_eq!(sim_tick_from_ms(far_ms), 1_000_000_003);

    let reqs = [
        (0, "agent.state", json!({"cmd": "agent.state"})),
        (
            far_ms,
            "agent.world",
            json!({
                "cmd": "agent.world",
                "World": "/home/alice/w1",
                "Authorization": "bearer-xyz",
                "items": [
                    {"TOKEN": "t1", "note": "see /private/var/tmp/a and /var/folders/x/y"}
                ]
            }),
        ),
    ];

    let mut jsonl = String::new();
    for (ms, action, req) in &reqs {
        let frame = rec.record(*ms, action, req).unwrap();
        let line = serde_json::to_string(&frame).unwrap();
        jsonl.push_str(&line);
        jsonl.push('\n');
    }

    assert_eq!(rec.frames(), 2);
    assert_eq!(rec.digest(), digest_jsonl(&jsonl));
    assert_eq!(rec.digest_hex(), format!("{:016x}", digest_jsonl(&jsonl)));

    assert_eq!(sanitize_args(&json!({"cmd": "agent.state"})), None);
    assert_eq!(sanitize_args(&json!(["not", "an", "object"])), None);
    let clean = sanitize_args(&reqs[1].2).unwrap();
    assert_eq!(clean["World"], "<redacted>");
    assert_eq!(clean["Authorization"], "<redacted>");
    assert_eq!(clean["items"][0]["TOKEN"], "<redacted>");
    assert_eq!(clean["items"][0]["note"], "see <path> and <path>");
}

#[test]
fn pack_mode_and_default_options_wire_consistently() {
    assert_eq!(PackMode::parse("  Default "), Some(PackMode::Default));
    assert_eq!(PackMode::parse("SANDBOX"), Some(PackMode::Sandbox));
    assert_eq!(PackMode::parse("minimal"), None);
    assert_eq!(PackMode::Default.as_str(), "default");
    assert_eq!(PackMode::Sandbox.as_str(), "sandbox");

    let opts = OpenOptions::default();
    assert_eq!(opts.profile, AgentProfile::Dev);
    assert_eq!(opts.packs, PackMode::Default);
    assert_eq!(opts.clock_mode, ClockMode::ThinkPause);
    assert!(opts.remote.is_none());
    assert!(!HOST_FRAME_INTERVAL.is_zero());
}
