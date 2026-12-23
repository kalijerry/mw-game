//! 斜杠命令执行：`agent.command`，复用 `mw-chat` 解析。

use crate::query::err;
use crate::session::Session;
use serde_json::{json, Value};

/// 执行一条斜杠命令并返回输出行。
pub fn handle(s: &mut Session, req: &Value) -> Value {
    let Some(text) = req.get("text").and_then(Value::as_str) else {
        return err("缺少 text 字符串参数");
    };
    let text = text.trim();
    if text.is_empty() {
        return err("命令文本不能为空");
    }
    let normalized = if text.starts_with('/') {
        text.to_owned()
    } else {
        format!("/{text}")
    };
    let lines = match mw_chat::parse(&normalized) {
        Err(e) => return err(&e),
        Ok(cmd) => match crate::host_command::exec(s, cmd) {
            Ok(out) => out,
            Err(e) => return err(&e),
        },
    };
    let t_ms = s.clock_ms();
    for line in &lines {
        s.events.push(t_ms, "chat", line.clone());
    }
    json!({"ok": true, "lines": lines})
}
