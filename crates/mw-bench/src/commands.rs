//! 命令日志数据结构、文本编解码与供电命令转换。

use mw_core::PowerCommand;
use serde_json::{json, Value};
use std::collections::BTreeMap;
/// 命令日志首行使用的格式版本号标识。
pub const LOG_FORMAT: &str = "mw-game/command-log/v1";
/// 命令日志中的单条指令记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// 指令触发的游戏时间戳（单位：毫秒）。
    pub at_ms: u64,
    /// 同一时刻内用于稳定排序的序号。
    pub seq: u64,
    /// 指令种类名称（非空）。
    pub kind: String,
    /// 指令附带的整数参数键值对。
    pub args: BTreeMap<String, i64>,
}
/// 包含目标名称、随机种子与有序指令列表的完整命令日志。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandLog {
    /// 回放目标名称（非空）。
    pub target: String,
    /// 回放使用的随机种子。
    pub seed: i64,
    /// 按 `(at_ms, seq)` 严格递增排列的命令记录。
    pub entries: Vec<LogEntry>,
}
/// 解析或校验命令日志时返回的错误，行号从 1 开始计（首行为头信息）。
#[derive(Debug, PartialEq, Eq)]
pub enum LogError {
    /// 头信息缺失、JSON 非法、格式标识不匹配或必填字段无效。
    BadHeader,
    /// 指定行的命令记录格式非法、类型不符或无法转换。
    BadLine(usize),
    /// 指定行的 `(at_ms, seq)` 小于前一条记录。
    OutOfOrder(usize),
    /// 指定行的 `(at_ms, seq)` 与前一条记录重复。
    DuplicateKey(usize),
    /// 指定行包含未定义的字段。
    UnknownField(usize),
}

fn unknown(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|m| m.keys().any(|k| !keys.contains(&k.as_str())))
}

impl CommandLog {
    /// 从按行分隔的 JSON 文本解析命令日志并执行顺序与字段校验。
    pub fn parse(text: &str) -> Result<Self, LogError> {
        use LogError::*;
        let mut rows = text.lines();
        let header: Value =
            serde_json::from_str(rows.next().ok_or(BadHeader)?).map_err(|_| BadHeader)?;
        if header["format"] != LOG_FORMAT {
            return Err(BadHeader);
        }
        if unknown(&header, &["format", "seed", "target"]) {
            return Err(UnknownField(1));
        }
        let target = header["target"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(BadHeader)?
            .into();
        let seed = header["seed"].as_i64().ok_or(BadHeader)?;
        let mut log = Self {
            target,
            seed,
            entries: vec![],
        };
        for (i, s) in rows.enumerate() {
            let line = i + 2;
            let bad = || BadLine(line);
            let v: Value = serde_json::from_str(s).map_err(|_| bad())?;
            if unknown(&v, &["at_ms", "seq", "kind", "args"]) {
                return Err(UnknownField(line));
            }
            let mut args = BTreeMap::new();
            if let Some(a) = v.get("args") {
                for (k, n) in a.as_object().ok_or_else(bad)? {
                    args.insert(k.clone(), n.as_i64().ok_or_else(bad)?);
                }
            }
            log.entries.push(LogEntry {
                at_ms: v["at_ms"].as_u64().ok_or_else(bad)?,
                seq: v["seq"].as_u64().ok_or_else(bad)?,
                kind: v["kind"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(bad)?
                    .into(),
                args,
            });
        }
        log.validate()?;
        Ok(log)
    }
    /// 校验所有指令的 `kind` 非空且 `(at_ms, seq)` 严格递增。
    pub fn validate(&self) -> Result<(), LogError> {
        let mut prev = None;
        for (i, e) in self.entries.iter().enumerate() {
            let key = (e.at_ms, e.seq);
            if e.kind.is_empty() {
                return Err(LogError::BadLine(i + 2));
            }
            if prev == Some(key) {
                return Err(LogError::DuplicateKey(i + 2));
            }
            if prev.is_some_and(|k| key < k) {
                return Err(LogError::OutOfOrder(i + 2));
            }
            prev = Some(key);
        }
        Ok(())
    }
    /// 将命令日志序列化为按行分隔的规范 JSON 文本。
    pub fn to_text(&self) -> String {
        let mut out =
            json!({"format":LOG_FORMAT,"target":self.target,"seed":self.seed}).to_string();
        out.push('\n');
        for e in &self.entries {
            let mut v = json!({"at_ms":e.at_ms,"seq":e.seq,"kind":e.kind});
            if !e.args.is_empty() {
                v["args"] = json!(e.args)
            }
            out.push_str(&v.to_string());
            out.push('\n');
        }
        out
    }
    /// 根据 `(at_ms, seq, kind)` 夹具元组构造目标为 `order-line`、种子为 0 的命令日志并校验。
    pub fn from_fixture_commands(cmds: &[(u64, u64, &str)]) -> Result<Self, LogError> {
        let entries = cmds
            .iter()
            .map(|&(at_ms, seq, kind)| LogEntry {
                at_ms,
                seq,
                kind: kind.into(),
                args: BTreeMap::new(),
            })
            .collect();
        let log = Self {
            entries,
            seed: 0,
            target: "order-line".into(),
        };
        log.validate()?;
        Ok(log)
    }
    /// 校验并将日志中的 `press_on` 与 `press_off` 记录转换为供电命令列表；若含参数或未知指令则报错。
    pub fn to_power_commands(&self) -> Result<Vec<PowerCommand>, LogError> {
        self.validate()?;
        self.entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                if !e.args.is_empty() {
                    return Err(LogError::BadLine(i + 2));
                }
                let powered = match e.kind.as_str() {
                    "press_on" => true,
                    "press_off" => false,
                    _ => return Err(LogError::BadLine(i + 2)),
                };
                Ok(PowerCommand {
                    at_ms: e.at_ms,
                    seq: e.seq,
                    powered,
                })
            })
            .collect()
    }
}
