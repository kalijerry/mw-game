//! 调试器从正在运行的游戏要联机操作记录（探针命令 `ops`）：
//! 把当前这一局的记录写成 `.mwop` 文件。文件放在时间线录制的目录里。

use mw_net::optrace::encode_with_server;
use serde_json::{json, Value};

/// 存一份，回文件路径。
pub(crate) fn save() -> Value {
    let Some(log) = super::text::ops_log() else {
        return json!({"ok": false, "error": "现在没有连着的世界"});
    };
    let events = log.events();
    if events.is_empty() {
        return json!({"ok": false, "error": "还没有记到操作，或这一版没有带操作记录"});
    }
    let bytes = encode_with_server(log.start_unix_ms(), &events, &log.server_records());
    let dir = mw_telemetry::probe::trace_dir();
    let path = dir.join("live.mwop");
    match std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, bytes)) {
        Ok(()) => json!({"ok": true, "path": path}),
        Err(e) => json!({"ok": false, "error": format!("记录没有存下来：{e}")}),
    }
}
