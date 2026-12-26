//! 命令分发入口：将 JSON 请求路由到对应的处理函数。

use crate::query::err;
use crate::session::{OpenOptions, Session};
use serde_json::{json, Value};
use std::path::PathBuf;

/// 判断命令名是否属于无头代理处理的命令。
pub fn is_agent_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "agent.state"
            | "agent.inventory"
            | "agent.look"
            | "agent.act"
            | "agent.wait"
            | "agent.blocks"
            | "agent.find"
            | "agent.command"
            | "agent.action"
            | "agent.interact"
            | "agent.window"
            | "agent.window_click"
            | "agent.events"
            | "agent.save"
            | "agent.quit"
            | "agent.world"
            | "agent.goto"
            | "agent.actors"
            | "agent.drops"
            | "agent.spawn_actor"
            | "agent.set_blocks"
            | "agent.trials"
            | "agent.disconnect"
            | "agent.reconnect"
            | "agent.think_pause"
    )
}

/// 在给定会话上执行一条代理命令并返回应答 JSON。
pub fn handle(session: &mut Session, req: &Value) -> Value {
    let Some(cmd) = req.get("cmd").and_then(Value::as_str) else {
        return err("请求缺少 cmd 字符串字段");
    };
    if cmd == "agent.think_pause" && session.is_remote() {
        return err("联机模式强制使用 realtime 时钟，禁止 think_pause");
    }
    if let Err(reason) = crate::profile::check_request(&session.policy, req) {
        return err(&reason);
    }
    let reply = match cmd {
        "agent.state" => {
            let mut v = crate::query::state(session);
            if v.get("egocentric").is_none() {
                v["egocentric"] = crate::ego_state::to_json(session);
            }
            v
        }
        "agent.inventory" => crate::query::inventory(session),
        "agent.look" => crate::input::look(session, req),
        "agent.act" => crate::input::act(session, req),
        "agent.wait" => crate::input::wait(session, req),
        "agent.blocks" => crate::query::blocks(session, req),
        "agent.find" => crate::query::find(session, req),
        "agent.command" => crate::command::handle(session, req),
        "agent.action" => crate::action::handle(session, req),
        "agent.interact" => crate::input::interact(session, req),
        "agent.window" => crate::window::query(session),
        "agent.window_click" => crate::window::click(session, req),
        "agent.events" => crate::query::events(session, req),
        "agent.save" => match session.save() {
            Ok(()) => json!({"ok": true, "dir": session.save_dir.to_string_lossy()}),
            Err(e) => err(&format!("存档失败：{e}")),
        },
        "agent.quit" => {
            if session.is_remote() {
                let _ = session.disconnect_remote();
                session.quit = true;
                json!({"ok": true, "saved": false, "disconnected": true})
            } else {
                let saved = session.save();
                session.quit = true;
                match saved {
                    Ok(()) => json!({"ok": true, "saved": true}),
                    Err(e) => {
                        json!({"ok": true, "saved": false, "warning": format!("退出前存档失败：{e}")})
                    }
                }
            }
        }
        "agent.disconnect" => match session.disconnect_remote() {
            Ok(()) => {
                json!({"ok": true, "disconnected": true, "state": crate::query::state_json(session)})
            }
            Err(e) => err(&e),
        },
        "agent.reconnect" => match session.reconnect_remote() {
            Ok(()) => {
                json!({"ok": true, "reconnected": true, "state": crate::query::state_json(session)})
            }
            Err(e) => err(&e),
        },
        "agent.think_pause" => err("无头代理不支持 agent.think_pause"),
        "agent.world" => switch_world(session, req),
        "agent.goto" => crate::goto::handle(session, req),
        "agent.actors" => crate::scene_tools::actors(session, req),
        "agent.drops" => crate::scene_tools::drops(session, req),
        "agent.spawn_actor" => crate::scene_tools::spawn_actor(session, req),
        "agent.set_blocks" => crate::scene_tools::set_blocks(session, req),
        "agent.trials" => crate::scene_tools::trials(),
        other => err(&format!("未知命令：{other}")),
    };
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        let elapsed_ms = session.clock_ms();
        if let Some(recorder) = &mut session.replay {
            if let Err(e) = recorder.record(elapsed_ms, cmd, req) {
                session
                    .events
                    .push(elapsed_ms, "notice", format!("回放录制失败：{e}"));
            }
        }
    }
    reply
}

fn switch_world(session: &mut Session, req: &Value) -> Value {
    let seed = req.get("seed").and_then(Value::as_i64);
    let trial = match req.get("trial") {
        Some(v) => match v.as_str() {
            Some(s) => Some(s.to_owned()),
            None => return err("trial 必须是字符串"),
        },
        None => None,
    };
    let creative = req
        .get("creative")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if session.profile() == mw_playtest::AgentProfile::Authentic && creative {
        return err("authentic 模式下禁止切换到创造模式");
    }
    let dir = match req.get("dir") {
        Some(v) => match v.as_str() {
            Some(s) => Some(PathBuf::from(s)),
            None => return err("dir 必须是字符串"),
        },
        None => None,
    };
    let flat = req.get("flat").and_then(Value::as_bool).unwrap_or(false);
    let packs = match req.get("packs") {
        Some(v) => match v.as_str().and_then(crate::args::PackMode::parse) {
            Some(p) => p,
            None => return err("packs 必须是 default 或 sandbox"),
        },
        None => session.packs(),
    };
    let opts = OpenOptions {
        seed,
        trial,
        creative,
        dir,
        flat,
        packs,
        profile: session.profile(),
        replay_out: None,
        clock_mode: session.clock_mode(),
        remote: None,
    };
    match session.replace_world(&opts) {
        Ok(()) => {
            let mut v = crate::query::state_json(session);
            v["ok"] = json!(true);
            v["dir"] = json!(session.save_dir.to_string_lossy());
            v
        }
        Err(e) => err(&format!("打开世界失败：{e}")),
    }
}
