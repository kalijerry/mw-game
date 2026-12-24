//! 从 `replay` 拆出：`record_global_input`、`global_stats`、`global_since` 等。

use super::*;

/// 向全局回放环记录一条输入动作。
pub fn record_global_input(
    sim_tick: u64,
    frame_index: u64,
    elapsed_ms: u64,
    duration_us: u64,
    action: impl Into<String>,
    args: Option<Value>,
) {
    if let Ok(mut r) = global_recorder().lock() {
        r.record_input(sim_tick, frame_index, elapsed_ms, duration_us, action, args);
    }
}

/// 读取全局回放环快照统计：`(条数, 累计丢弃条数)`。
pub fn global_stats() -> (usize, u64) {
    global_recorder()
        .lock()
        .map(|r| (r.len(), r.dropped()))
        .unwrap_or((0, 0))
}

/// 查询全局回放环增量条目。
pub fn global_since(since: u64, limit: usize) -> Vec<ReplayEntry> {
    global_recorder()
        .lock()
        .map(|r| r.since(since, limit))
        .unwrap_or_default()
}

/// 复制一份全局回放环快照，保留每条记录的 `kind` 与 `duration_us`。
pub fn clone_global() -> ReplayRecorder {
    global_recorder()
        .lock()
        .map(|r| r.clone())
        .unwrap_or_default()
}
