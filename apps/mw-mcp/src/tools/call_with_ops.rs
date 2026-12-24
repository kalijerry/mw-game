//! 从 `tools` 拆出：`call_with`、`call`、`read_report` 等。

use super::*;

/// 通过管理器分发一次工具调用（严格执行角色默认拒绝白名单）。
pub fn call_with(manager: &mut Manager, name: &str, args: &Value) -> CallOutcome {
    if policy::is_known_static_tool(name) {
        if let Err(err) = policy::check_static_tool(manager.role(), name) {
            return CallOutcome {
                value: Err(err),
                list_changed: false,
            };
        }
    }
    match name {
        "mw_launch" => {
            let value = manager.launch(args);
            let list_changed = value.is_ok();
            CallOutcome {
                value,
                list_changed,
            }
        }
        "mw_batch" => crate::batch::run(manager, args),
        "mw_targets" => CallOutcome {
            value: Ok(manager.list_targets()),
            list_changed: false,
        },
        "mw_select" => {
            let value = manager.select(args);
            let list_changed = value.is_ok();
            CallOutcome {
                value,
                list_changed,
            }
        }
        "mw_stop" => {
            let value = manager.stop(args);
            let list_changed = value.is_ok();
            CallOutcome {
                value,
                list_changed,
            }
        }
        "mw_read_report" => CallOutcome {
            value: read_report(args),
            list_changed: false,
        },
        "mw_evidence" => CallOutcome {
            value: evidence::export_evidence(manager, args),
            list_changed: false,
        },
        "mw_report_export" => CallOutcome {
            value: evidence::export_report(manager, args),
            list_changed: false,
        },
        _ => {
            let value = if let Some((_, cmd)) = FORWARD.iter().find(|(n, _)| *n == name) {
                call_probe(manager, cmd, args)
            } else {
                call_dynamic(manager, name, args)
            };
            CallOutcome {
                value,
                list_changed: false,
            }
        }
    }
}

/// 兼容旧接口：无管理器上下文地执行一次静态工具调用。
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let mut manager = Manager::new();
    call_with(&mut manager, name, args)
        .value
        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
}

pub(super) fn read_report(args: &Value) -> Result<Value, String> {
    let path = args["path"].as_str().ok_or("缺少 path")?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("读不了 {path}：{e}"))?;
    serde_json::from_str::<Value>(&text).map_err(|e| format!("报告不是合法 JSON：{e}"))
}

pub(super) fn call_probe(manager: &Manager, cmd: &str, args: &Value) -> Result<Value, String> {
    let mut req = args.as_object().cloned().unwrap_or_default();
    if manager.role() == McpRole::Oracle && cmd == "hotspots" {
        // oracle 角色只允许只读查询热点，剥离会修改检测器状态的字段。
        req.remove("enable");
        req.remove("sample_every");
        req.remove("reset");
    }
    req.insert("cmd".into(), json!(cmd));
    let timeout = req
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .map(|ms| Duration::from_millis(ms.saturating_add(5_000)))
        .unwrap_or_else(|| Duration::from_secs(10));
    let reply = if let Some(dir) = manager.current_dir() {
        client::ask_at(dir, Value::Object(req), timeout)?
    } else {
        client::ask(Value::Object(req))?
    };
    if reply["ok"] == json!(false) {
        return Err(reply["error"].as_str().unwrap_or("探针返回错误").into());
    }
    Ok(reply)
}

pub(super) fn call_dynamic(
    manager: &mut Manager,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    let dir = manager
        .active_dir()
        .ok_or_else(|| format!("没有工具 {name}，且当前没有在线的代理目标"))?;
    let ep_profile = client::discover_at(&dir).ok().and_then(|ep| ep.profile);
    let (host_cmd, timeout_ms) = if let Some(t) = manager.lookup_agent_tool(name) {
        (t.host_name, t.timeout_ms)
    } else if let Some(cmd) = agent::fallback_host_name(name) {
        (cmd, agent::DEFAULT_AGENT_TIMEOUT_MS)
    } else {
        return Err(format!("没有工具 {name}"));
    };
    policy::check_host_command(
        manager.role(),
        ep_profile.as_deref(),
        manager.allows_think_pause(),
        &host_cmd,
    )?;
    agent::call_host_tool(&dir, &host_cmd, args, timeout_ms)
}
