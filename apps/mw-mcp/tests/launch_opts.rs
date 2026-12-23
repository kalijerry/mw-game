//! `mw-mcp` 命令行参数解析与 `mw_launch` 试玩参数（后端、双时钟、证据目录、截图上限）测试。

use mw_mcp::launch_opts::{parse_cli_args, validate_launch_opts, RenderBackend};
use mw_playtest::{ClockMode, McpRole};
use serde_json::json;

#[test]
fn cli_args_parse_role_and_reject_invalid() {
    assert_eq!(parse_cli_args::<_, &str>([]).unwrap().role, McpRole::Dev);
    let p = parse_cli_args([
        "--mcp-role=player",
        "--probe-port=9001",
        "--max-shot-edge=1024",
    ])
    .unwrap();
    assert_eq!(
        (p.role, p.probe_port, p.max_shot_edge),
        (McpRole::Player, Some(9001), Some(1024))
    );
    assert_eq!(
        parse_cli_args(["--mcp-role", "oracle"]).unwrap().role,
        McpRole::Oracle
    );
    assert!(parse_cli_args(["--mcp-role=admin"]).is_err());
    assert!(parse_cli_args(["--probe-port=0"]).is_err());
    assert!(parse_cli_args(["--max-shot-edge=16"]).is_err());
}

#[test]
fn launch_opts_reject_think_pause_on_multiplayer_perf_and_server() {
    let sp = validate_launch_opts(
        "desktop",
        &json!({
            "profile": "authentic",
            "backend": "metal",
            "clock": "think-pause",
            "evidence_dir": "out/ev",
            "max_shot_edge": 1280,
        }),
    )
    .unwrap();
    assert_eq!(sp.backend, Some(RenderBackend::Metal));
    assert_eq!(sp.clock, Some(ClockMode::ThinkPause));
    assert!(sp.allows_think_pause());

    for (kind, args) in [
        (
            "desktop",
            json!({"clock": "think-pause", "multiplayer": true}),
        ),
        (
            "desktop",
            json!({"clock": "think_pause", "perf_sensitive": true}),
        ),
        ("server", json!({"clock": "think-pause"})),
        ("desktop", json!({"backend": "vulkan"})),
        ("desktop", json!({"profile": "cheat"})),
    ] {
        assert!(validate_launch_opts(kind, &args).is_err(), "{kind} {args}");
    }
}
