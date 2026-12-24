//! 探针命令 `diag`：给 AI 读的当前状况文本。
//!
//! 文本由宿主写：统一格式在 `mw-optrace`，而本包会被运行内核依赖，不能引它。

use crate::Telemetry;
use serde_json::{json, Value};
use std::sync::OnceLock;

/// 照当前收集到的数据写一份文本。
pub type Writer = fn(&Telemetry) -> String;

static WRITER: OnceLock<Writer> = OnceLock::new();

/// 宿主登记写法；只认第一次。
pub fn provide(writer: Writer) {
    let _ = WRITER.set(writer);
}

pub(crate) fn reply(hub: &Telemetry) -> Value {
    match WRITER.get() {
        Some(write) => json!({"ok": true, "text": write(hub)}),
        None => json!({"ok": false, "error": "这个程序不提供文本报告"}),
    }
}
