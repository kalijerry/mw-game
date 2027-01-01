//! `mw-mcp` 纯 CPU 公开 API 接线与边界契约集成测试。

use mw_mcp::agent::{
    fallback_host_name, host_to_mcp_name, map_host_tool, DEFAULT_AGENT_TIMEOUT_MS,
};
use mw_mcp::batch::{run as run_batch, MAX_BATCH_STEPS};
use mw_mcp::content::{build_call_result, supports_structured};
use mw_mcp::launch::Manager;
use mw_mcp::launch_opts::{
    parse_cli_args, parse_clock_mode, validate_launch_opts, LaunchOpts, RenderBackend,
};
use mw_mcp::policy::{
    check_endpoint_profile, check_host_command, check_static_tool, dynamic_policy,
    is_known_static_tool, is_static_tool_allowed, resolve_fallback_host_cmd, CMD_THINK_PAUSE,
};
use mw_mcp::resources::{list_resources, read_resource, URI_MISSIONS, URI_SHOTS_MANIFEST};
use mw_mcp::rpc::Server;
use mw_mcp::server::{build_server_plan, pick_listen_addr};
use mw_mcp::tools::{static_list, static_list_for};
use mw_playtest::{ClockMode, McpRole, CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES};
use serde_json::{json, Value};
use std::path::Path;

#[test]
fn agent_tool_mapping_and_fallback_names() {
    assert_eq!(host_to_mcp_name("agent.state"), "mw_agent_state");
    assert_eq!(host_to_mcp_name("oracle.events"), "mw_oracle_events");
    assert_eq!(host_to_mcp_name("a.b.c"), "mw_a_b_c");

    assert!(map_host_tool(&json!({})).is_none());
    assert!(map_host_tool(&json!({"name": ""})).is_none());

    let mapped = map_host_tool(&json!({
        "name": "agent.look_delta",
        "timeout_ms": 0,
    }))
    .unwrap();
    assert_eq!(mapped.mcp_name, "mw_agent_look_delta");
    assert_eq!(mapped.host_name, "agent.look_delta");
    assert_eq!(mapped.timeout_ms, DEFAULT_AGENT_TIMEOUT_MS);
    assert_eq!(mapped.schema["title"], "agent.look_delta");
    assert_eq!(mapped.schema["description"], "");
    assert_eq!(mapped.schema["annotations"]["readOnlyHint"], false);
    assert_eq!(mapped.schema["annotations"]["destructiveHint"], true);
    assert_eq!(mapped.schema["annotations"]["idempotentHint"], false);
    assert_eq!(mapped.schema["annotations"]["openWorldHint"], false);

    let ro = map_host_tool(&json!({
        "name": "agent.ui",
        "title": "UI Tree",
        "description": "Read UI",
        "readOnly": true,
        "timeout_ms": 4200,
    }))
    .unwrap();
    assert_eq!(ro.timeout_ms, 4200);
    assert_eq!(ro.schema["annotations"]["readOnlyHint"], true);
    assert_eq!(ro.schema["annotations"]["destructiveHint"], false);
    assert_eq!(ro.schema["annotations"]["idempotentHint"], true);

    assert_eq!(
        resolve_fallback_host_cmd("mw_audio_cues").as_deref(),
        Some(CMD_AUDIO_CUES)
    );
    assert_eq!(
        resolve_fallback_host_cmd("mw_audio_anomalies").as_deref(),
        Some(CMD_AUDIO_ANOMALIES)
    );
    assert_eq!(
        resolve_fallback_host_cmd("mw_oracle_status").as_deref(),
        Some("oracle.status")
    );
    assert_eq!(
        resolve_fallback_host_cmd("mw_agent_wait").as_deref(),
        Some("agent.wait")
    );
    assert_eq!(fallback_host_name("mw_oracle_"), None);
    assert_eq!(fallback_host_name("mw_agent_"), None);
    assert_eq!(fallback_host_name("mw_status"), None);
}

#[test]
fn policy_static_tools_profile_and_think_pause_matrix() {
    let all = static_list();
    assert!(!all.is_empty());
    for entry in &all {
        let name = entry["name"].as_str().unwrap();
        assert!(is_known_static_tool(name), "missing known tool: {name}");
    }
    assert!(!is_known_static_tool("mw_nonexistent_tool"));

    for role in [McpRole::Player, McpRole::Oracle, McpRole::Dev] {
        for entry in static_list_for(role) {
            let name = entry["name"].as_str().unwrap();
            assert!(is_static_tool_allowed(role, name));
            assert!(check_static_tool(role, name).is_ok());
        }
    }
    assert!(check_static_tool(McpRole::Player, "mw_status").is_err());
    assert!(check_static_tool(McpRole::Oracle, "mw_read_report").is_err());

    assert!(check_endpoint_profile(McpRole::Player, Some("authentic")).is_ok());
    assert!(check_endpoint_profile(McpRole::Player, Some("dev")).is_err());
    assert!(check_endpoint_profile(McpRole::Player, None).is_err());
    assert!(check_endpoint_profile(McpRole::Oracle, None).is_ok());
    assert!(check_endpoint_profile(McpRole::Dev, Some("dev")).is_ok());

    let deny_all = dynamic_policy(McpRole::Player, Some("dev"), true);
    assert!(deny_all.check_command("agent.state").is_err());

    assert!(check_host_command(McpRole::Player, Some("authentic"), true, CMD_THINK_PAUSE).is_ok());
    assert!(
        check_host_command(McpRole::Player, Some("authentic"), false, CMD_THINK_PAUSE).is_err()
    );
    assert!(check_host_command(McpRole::Player, Some("authentic"), true, "oracle.status").is_err());
    assert!(check_host_command(McpRole::Oracle, Some("authentic"), false, "oracle.status").is_ok());
    assert!(check_host_command(
        McpRole::Oracle,
        Some("authentic"),
        false,
        CMD_AUDIO_ANOMALIES
    )
    .is_ok());
    assert!(check_host_command(McpRole::Oracle, Some("authentic"), false, CMD_AUDIO_CUES).is_err());
    assert!(check_host_command(McpRole::Oracle, Some("authentic"), false, "agent.state").is_err());
    assert!(check_host_command(McpRole::Dev, Some("dev"), false, "agent.command").is_ok());
}

#[test]
fn content_structured_flag_and_call_result_shapes() {
    assert!(!supports_structured("2024-11-05"));
    assert!(!supports_structured("2025-03-26"));
    assert!(supports_structured("2025-06-18"));
    assert!(supports_structured("2026-01-01"));

    let err = build_call_result(Err("boom".into()), true, true);
    assert_eq!(err["isError"], true);
    assert_eq!(err["content"][0]["text"], "boom");
    assert!(err.get("structuredContent").is_none());

    let obj = build_call_result(Ok(json!({"path": "out.txt", "n": 3})), true, true);
    assert_eq!(obj["isError"], false);
    assert_eq!(obj["structuredContent"]["n"], 3);
    assert_eq!(obj["content"].as_array().unwrap().len(), 1);

    let arr = build_call_result(Ok(json!([1, 2])), true, false);
    assert_eq!(arr["isError"], false);
    assert!(arr.get("structuredContent").is_none());
}

#[test]
fn launch_opts_cli_flags_backends_and_validation_edges() {
    let parsed = parse_cli_args(["--probe-port", "8080", "--max-shot-edge", "512"]).unwrap();
    assert_eq!(parsed.probe_port, Some(8080));
    assert_eq!(parsed.max_shot_edge, Some(512));
    assert_eq!(parsed.role, McpRole::Dev);

    for bad in [
        vec!["--unknown"],
        vec!["--mcp-role"],
        vec!["--probe-port", "not-a-num"],
        vec!["--max-shot-edge", "8193"],
    ] {
        assert!(parse_cli_args(bad).is_err());
    }

    assert_eq!(RenderBackend::parse(" WGPU ").unwrap(), RenderBackend::Wgpu);
    assert_eq!(RenderBackend::parse("Metal").unwrap(), RenderBackend::Metal);
    assert_eq!(RenderBackend::Metal.as_str(), "metal");
    assert_eq!(
        parse_clock_mode(" THINK_PAUSE ").unwrap(),
        ClockMode::ThinkPause
    );
    assert_eq!(parse_clock_mode("realtime").unwrap(), ClockMode::Realtime);
    assert!(parse_clock_mode("paused").is_err());
    assert_eq!(LaunchOpts::clock_str(ClockMode::Realtime), "realtime");
    assert_eq!(LaunchOpts::clock_str(ClockMode::ThinkPause), "think-pause");

    let metal_default = validate_launch_opts("desktop", &json!({"metal": true})).unwrap();
    assert_eq!(metal_default.backend, Some(RenderBackend::Metal));
    assert!(metal_default.allows_think_pause());

    let rt = validate_launch_opts("desktop", &json!({"clock": "realtime"})).unwrap();
    assert!(!rt.allows_think_pause());

    let nullable = validate_launch_opts(
        "desktop",
        &json!({"profile": null, "backend": null, "clock": null, "evidence_dir": null, "max_shot_edge": null}),
    )
    .unwrap();
    assert_eq!(nullable, LaunchOpts::default());

    for args in [
        json!({"clock": "think-pause", "mode": "remote"}),
        json!({"clock": "think-pause", "remote": "127.0.0.1:9000"}),
        json!({"clock": "think-pause", "server": "host"}),
        json!({"clock": "think-pause", "mode": "perf"}),
        json!({"clock": "think-pause", "bench": true}),
        json!({"profile": 123}),
        json!({"backend": 123}),
        json!({"clock": 123}),
        json!({"evidence_dir": "  "}),
        json!({"evidence_dir": "bad\0dir"}),
        json!({"evidence_dir": 42}),
        json!({"max_shot_edge": "128"}),
        json!({"max_shot_edge": 63}),
    ] {
        assert!(validate_launch_opts("desktop", &args).is_err(), "{args}");
    }
}

#[test]
fn batch_limits_missing_tool_and_role_guard() {
    let mut dev = Manager::new();
    assert!(run_batch(&mut dev, &json!({})).value.is_err());
    assert!(run_batch(&mut dev, &json!({"steps": []})).value.is_err());
    let too_many = vec![json!({"tool": "mw_targets"}); MAX_BATCH_STEPS + 1];
    assert!(run_batch(&mut dev, &json!({"steps": too_many}))
        .value
        .is_err());

    let stop_early = run_batch(&mut dev, &json!({"steps": [{}, {"tool": "mw_targets"}]}))
        .value
        .unwrap();
    assert_eq!(stop_early["ok"], false);
    assert_eq!(stop_early["completed"], 1);
    assert_eq!(stop_early["stopped"], true);

    let cont = run_batch(
        &mut dev,
        &json!({"stop_on_error": false, "steps": [{}, {"tool": "mw_targets"}]}),
    )
    .value
    .unwrap();
    assert_eq!(cont["ok"], false);
    assert_eq!(cont["completed"], 2);
    assert_eq!(cont["stopped"], false);

    let mut player = Manager::with_role(McpRole::Player);
    let blocked = run_batch(&mut player, &json!({"steps": [{"tool": "mw_targets"}]}))
        .value
        .unwrap();
    assert_eq!(blocked["ok"], false);
    assert_eq!(blocked["results"][0]["ok"], false);
}

#[test]
fn server_plan_ports_resources_and_rpc_wiring() {
    assert_eq!(
        pick_listen_addr(&json!({"port": 28123})).unwrap(),
        "127.0.0.1:28123"
    );
    assert!(pick_listen_addr(&json!({"port": 0})).is_err());
    assert!(pick_listen_addr(&json!({"port": 65536})).is_err());

    let (argv, cfg) = build_server_plan(
        Path::new("srv-dir"),
        "127.0.0.1:28124",
        Path::new("srv-dir/stop"),
        &json!({"world": "w", "invite": "i", "admin": "a", "view": 8}),
    );
    assert!(cfg.is_none());
    assert!(argv.windows(2).any(|w| w == ["--invite", "i"]));
    assert!(argv.windows(2).any(|w| w == ["--admin", "a"]));
    assert!(argv.windows(2).any(|w| w == ["--view", "8"]));

    let player_res = list_resources(McpRole::Player);
    assert_eq!(player_res.len(), 1);
    assert_eq!(player_res[0]["uri"], URI_MISSIONS);
    let oracle_res = list_resources(McpRole::Oracle);
    assert_eq!(oracle_res.len(), 2);
    assert_eq!(oracle_res[1]["uri"], URI_SHOTS_MANIFEST);

    let player_mgr = Manager::with_role(McpRole::Player);
    assert!(read_resource(&player_mgr, URI_SHOTS_MANIFEST).is_err());
    assert!(read_resource(&player_mgr, "mw://unknown").is_err());

    let mut srv = Server::default();
    assert!(srv
        .handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
        .is_empty());
    let parse_err: Value = serde_json::from_str(&srv.handle_line("{bad")[0]).unwrap();
    assert_eq!(parse_err["error"]["code"], -32700);
    let (ping, notes) = srv.handle(&json!({"jsonrpc": "2.0", "id": 7, "method": "ping"}));
    assert!(notes.is_empty());
    assert_eq!(ping.unwrap()["result"], json!({}));

    let opts = parse_cli_args(["--mcp-role=oracle", "--max-shot-edge=640"]).unwrap();
    let mut oracle_srv = Server::with_cli_opts(opts);
    assert_eq!(oracle_srv.manager.role(), McpRole::Oracle);
    let (unknown, _) = oracle_srv.handle(&json!({
        "jsonrpc": "2.0", "id": 8, "method": "tools/call",
        "params": {"name": "mw_no_such_tool", "arguments": {}}
    }));
    assert_eq!(unknown.unwrap()["result"]["isError"], true);
}
