//! 联机/本地服务模式下 `agent.command` 等待服务端回执的纯辅助逻辑。

use super::parse;
use mw_chat::{Command, Line, Submitted};
use serde_json::{json, Value};
use std::time::Duration;

/// 联机指令等待服务端回执的默认超时时间。
pub const DEFAULT_COMMAND_WAIT_MS: u64 = 5_000;
/// 为 `ext.rs` 通道超时预留的提前量，便于优先返回结构化超时 JSON。
const CHANNEL_MARGIN_MS: u64 = 200;
/// 聊天日志快照保留的末尾行数（用于环形缓冲满时的增量识别）。
const TAIL_SAMPLE: usize = 16;

/// 聊天日志快照，用于在追加（含环形覆盖）后提取新增文本行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMark {
    len: usize,
    tail: Vec<(String, u64)>,
}

impl ChatMark {
    /// 记录当前聊天日志末尾状态，用于后续增量提取。
    pub fn capture(lines: &[&Line]) -> Self {
        let start = lines.len().saturating_sub(TAIL_SAMPLE);
        let tail = lines[start..]
            .iter()
            .map(|l| (l.text.clone(), l.born.to_bits()))
            .collect();
        Self {
            len: lines.len(),
            tail,
        }
    }

    /// 提取自快照以来新增的聊天行文本（按旧到新顺序）。
    pub fn collect_since(&self, lines: &[&Line]) -> Vec<String> {
        if lines.len() > self.len {
            return lines[self.len..].iter().map(|l| l.text.clone()).collect();
        }
        if lines.len() < self.len || self.tail.is_empty() {
            return Vec::new();
        }
        let k = self.tail.len().min(lines.len());
        let base = lines.len() - k;
        for added in 0..=k {
            let suffix_matches = (0..(k - added)).all(|i| {
                let line = lines[base + i];
                let (ref text, born_bits) = self.tail[self.tail.len() - k + added + i];
                line.text == *text && line.born.to_bits() == born_bits
            });
            if suffix_matches {
                if added == 0 {
                    return Vec::new();
                }
                return lines[lines.len() - added..]
                    .iter()
                    .map(|l| l.text.clone())
                    .collect();
            }
        }
        lines[base..].iter().map(|l| l.text.clone()).collect()
    }
}

/// 轮询 `agent.command` 回执时的判定结果。
#[derive(Clone, Debug, PartialEq)]
pub enum PollOutcome {
    /// 尚未收到回执且未超时，继续等待。
    Pending,
    /// 已收到新增回执文本，结束等待并应答。
    Reply(Value),
    /// 超过等待时长仍未收到回执，返回超时兜底应答。
    Timeout(Value),
}

/// 解析 `agent.command` 文本为聊天提交项（无前导 `/` 时自动补齐）。
pub fn parse_submitted_command(req: &Value) -> Result<Submitted, String> {
    let text = parse::parse_command(req)?;
    let line = if text.starts_with('/') {
        text
    } else {
        format!("/{text}")
    };
    Ok(match mw_chat::parse(&line) {
        Ok(cmd) => Submitted::Command(cmd),
        Err(e) => Submitted::Invalid(e),
    })
}

/// 根据请求参数解析联机指令等待回执的超时时长。
pub fn parse_command_timeout(req: &Value) -> Duration {
    let Some(ms) = req.get("timeout_ms").and_then(Value::as_u64) else {
        return Duration::from_millis(DEFAULT_COMMAND_WAIT_MS);
    };
    let clamped = ms.clamp(500, 120_000);
    Duration::from_millis(clamped.saturating_sub(CHANNEL_MARGIN_MS).max(300))
}

/// 这些指令在联机模式下仅修改本地界面状态且不写聊天行、也不发往服务端。
pub fn is_silent_local_remote_cmd(submitted: &Submitted) -> bool {
    matches!(
        submitted,
        Submitted::Command(Command::ClearChat | Command::Map)
    )
}

/// 构造 `agent.command` 正常收到应答（含服务端成功或错误原话）的 JSON。
pub fn command_reply_json(lines: Vec<String>, remote: bool) -> Value {
    if remote {
        json!({"ok": true, "remote": true, "lines": lines})
    } else {
        json!({"ok": true, "lines": lines})
    }
}

/// 构造 `agent.command` 等待服务端回执超时的 JSON。
pub fn command_timeout_json() -> Value {
    json!({
        "ok": false,
        "remote": true,
        "lines": [],
        "timed_out": true,
        "error": "等待服务端指令回执超时",
    })
}

/// 根据本次收集到的新增聊天行和是否超时决定轮询结果。
///
/// 若超时瞬间恰好收到回执，优先返回回执而非误报超时。
pub fn resolve_command_poll(lines: Vec<String>, timed_out: bool) -> PollOutcome {
    if !lines.is_empty() {
        return PollOutcome::Reply(command_reply_json(lines, true));
    }
    if timed_out {
        return PollOutcome::Timeout(command_timeout_json());
    }
    PollOutcome::Pending
}

#[cfg(test)]
mod tests;
