//! 从 `shell_pump` 拆出：`handle_loading_cmd`、`pump_loading`。

use super::*;

/// 在加载页执行一条立即命令（纯分派逻辑，便于单元测试）。
pub fn handle_loading_cmd(
    state: &mut LoadingAgentState,
    req: &Value,
    now: Instant,
) -> (Value, LoadingPumpExit) {
    if let Err(e) = profile::check_request(profile::active_profile(), req) {
        return (agent::err_json(e), LoadingPumpExit::Stay);
    }
    let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
    match cmd {
        "agent.state" | "agent.ego_state" => (state.progress_json(now), LoadingPumpExit::Stay),
        "agent.ui" => (
            json!({"ok": true, "screen": "loading", "elements": agent::ui_snapshot()}),
            LoadingPumpExit::Stay,
        ),
        "agent.events" => {
            let events = profile::sanitize_events(
                agent::events_since(parse::parse_events(req)),
                profile::active_profile(),
                false,
            );
            (json!({"ok": true, "events": events}), LoadingPumpExit::Stay)
        }
        "agent.think_pause" => (
            agent::err_json("加载页不支持 agent.think_pause"),
            LoadingPumpExit::Stay,
        ),
        "agent.key" => match parse_input::parse_key_req(req) {
            Ok(kr) if kr.key.code == winit::keyboard::KeyCode::Escape => {
                state.mark_cancelled();
                (
                    json!({"ok": true, "screen": "loading", "cancelled": true}),
                    LoadingPumpExit::Cancel,
                )
            }
            Ok(_) => (
                agent::err_json("加载页仅支持只读查询或按 Escape 取消"),
                LoadingPumpExit::Stay,
            ),
            Err(e) => (agent::err_json(e), LoadingPumpExit::Stay),
        },
        "agent.quit" => {
            state.mark_cancelled();
            (json!({"ok": true, "quitting": true}), LoadingPumpExit::Quit)
        }
        other => (
            agent::err_json(format!("当前处于 loading 界面，不支持命令 {other}")),
            LoadingPumpExit::Stay,
        ),
    }
}

/// 驱动加载页的代理邮箱、跨帧等待与超时/取消判定。
pub fn pump_loading(
    window: &winit::window::Window,
    runner: &mut TaskRunner,
    loading: &mut LoadingAgentState,
    job_id: u64,
) -> LoadingPumpExit {
    actuate::set_think_paused(false);
    let now = Instant::now();
    loading.observe(now, job_id);
    let (ms, pend) = (loading.elapsed_ms(now), agent::mailbox_pending());
    agent::oracle::poll_non_play("loading", true, ms, pend);
    let size = window.inner_size();
    agent::set_window_size(size.width, size.height);
    agent::poll_shot_timeout();

    let mut exit = LoadingPumpExit::Stay;
    agent::drain_mailbox(|req| {
        let (resp, next) = handle_loading_cmd(loading, req, now);
        agent::oracle::record_replay_req(req, 0);
        if next != LoadingPumpExit::Stay {
            exit = next;
        }
        resp
    });
    if exit != LoadingPumpExit::Stay {
        loading.reset();
        return exit;
    }
    if loading.check_timeout(now) {
        let elapsed = loading.elapsed_ms(now);
        agent::record_event(elapsed, "notice", "loading timed out");
        loading.reset();
        return LoadingPumpExit::Timeout("世界加载超时".into());
    }
    if let TickStep::FinishWait { events_from, reply } = runner.tick(now) {
        let evs = profile::sanitize_events(
            agent::events_since(events_from),
            profile::active_profile(),
            false,
        );
        let _ = reply.send(json!({
            "ok": true,
            "screen": "loading",
            "loading": loading.progress_json(now)["loading"],
            "events": evs,
        }));
    }
    if !runner.busy() {
        if let Some(item) = agent::pop_deferred() {
            loading_info::dispatch_deferred(item, runner, now, window);
        }
    }
    LoadingPumpExit::Stay
}
