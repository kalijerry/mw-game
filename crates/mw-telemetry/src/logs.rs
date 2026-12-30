//! 有界日志环：保留最近若干条，可按级别、关键字和序号过滤。

use std::collections::VecDeque;

/// 日志严重级别，按从低到高排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// 最细粒度的跟踪日志。
    Trace,
    /// 调试诊断日志。
    Debug,
    /// 常规运行信息。
    Info,
    /// 警告信息。
    Warn,
    /// 错误信息。
    Error,
}

impl Level {
    /// 返回小写级别名称。
    pub fn name(self) -> &'static str {
        ["trace", "debug", "info", "warn", "error"][self as usize]
    }
    /// 解析级别名称（不区分大小写，接受 `warning` 作为 [`Self::Warn`] 别名）。
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "trace" => Self::Trace,
            "debug" => Self::Debug,
            "info" => Self::Info,
            "warn" | "warning" => Self::Warn,
            "error" => Self::Error,
            _ => return None,
        })
    }
}

/// 日志环中保存的一条日志记录。
#[derive(Clone, Debug)]
pub struct LogEntry {
    /// 单调递增序号，从 1 开始；客户端用它做增量拉取。
    pub seq: u64,
    /// 记录时刻距启动的毫秒数。
    pub t_ms: u64,
    /// 日志级别。
    pub level: Level,
    /// 来源模块或目标标识。
    pub target: String,
    /// 日志正文。
    pub message: String,
}

/// 固定容量的内存日志环，超出上限时淘汰最旧条目。
pub struct LogRing {
    cap: usize,
    next: u64,
    items: VecDeque<LogEntry>,
}

impl LogRing {
    /// 创建容量至少为 1 的日志环。
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            next: 1,
            items: VecDeque::new(),
        }
    }

    /// 追加一条日志并分配递增序号。
    pub fn push(&mut self, t_ms: u64, level: Level, target: &str, message: &str) {
        if self.items.len() == self.cap {
            self.items.pop_front();
        }
        self.items.push_back(LogEntry {
            seq: self.next,
            t_ms,
            level,
            target: target.into(),
            message: message.into(),
        });
        self.next += 1;
    }

    /// 序号大于 `since` 且级别不低于 `min`、含关键字的最近 `limit` 条，旧到新。
    pub fn query(
        &self,
        since: u64,
        min: Level,
        contains: Option<&str>,
        limit: usize,
    ) -> Vec<LogEntry> {
        let mut hit: Vec<_> = self
            .items
            .iter()
            .rev()
            .filter(|e| e.seq > since && e.level >= min)
            .filter(|e| contains.is_none_or(|c| e.message.contains(c) || e.target.contains(c)))
            .take(limit)
            .cloned()
            .collect();
        hit.reverse();
        hit
    }

    /// 返回因超出容量而被淘汰的日志条数。
    pub fn dropped(&self) -> u64 {
        self.next - 1 - self.items.len() as u64
    }
}
