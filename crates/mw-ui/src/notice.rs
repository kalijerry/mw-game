//! 通知 FIFO 队列：同帧多条通知按入队顺序逐条展示，不互相覆盖丢失。

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// 默认单条通知展示时长。
pub const DEFAULT_NOTICE_TTL: Duration = Duration::from_secs(3);

/// 通知语义级别（用于多条堆叠语义 Toast 的色阶与图标映射）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoticeLevel {
    /// 常规信息。
    #[default]
    Info,
    /// 操作成功或目标达成。
    Success,
    /// 警示或需要注意的状态。
    Warning,
    /// 错误或高危告警。
    Error,
}

/// 通知 FIFO 队列。
///
/// 同帧入队的多条通知按先入先出顺序展示；上一条过期或主动清除后，
/// 下一条才开始计时展示，避免同帧批量错误只剩最后一条。
/// 同时支持 4 级语义 [`NoticeLevel`] 扩展接口，既有方法完全向后兼容。
#[derive(Debug, Clone, Default)]
pub struct NoticeQueue {
    current: Option<(String, Instant, NoticeLevel)>,
    pending: VecDeque<(String, Duration, NoticeLevel)>,
}

impl NoticeQueue {
    /// 创建空通知队列。
    pub fn new() -> Self {
        Self::default()
    }

    /// 以默认展示时长与 [`NoticeLevel::Info`] 将一条通知加入队尾；空字符串会被忽略。
    pub fn push(&mut self, text: impl Into<String>, now: Instant) {
        self.push_for(text, DEFAULT_NOTICE_TTL, now);
    }

    /// 以指定语义级别和默认展示时长将一条通知加入队尾；空字符串会被忽略。
    pub fn push_level(&mut self, text: impl Into<String>, level: NoticeLevel, now: Instant) {
        self.push_level_for(text, level, DEFAULT_NOTICE_TTL, now);
    }

    /// 以指定展示时长将一条通知加入队尾；空字符串会被忽略。
    pub fn push_for(&mut self, text: impl Into<String>, ttl: Duration, now: Instant) {
        self.push_level_for(text, NoticeLevel::Info, ttl, now);
    }

    /// 以指定语义级别与展示时长将一条通知加入队尾；空字符串会被忽略。
    pub fn push_level_for(
        &mut self,
        text: impl Into<String>,
        level: NoticeLevel,
        ttl: Duration,
        now: Instant,
    ) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        if self.current.is_none() {
            self.current = Some((text, now + ttl, level));
        } else {
            self.pending.push_back((text, ttl, level));
        }
    }

    /// 若与当前展示项或队尾待展示项完全相同则跳过，避免重复告警刷屏。
    pub fn push_dedup(&mut self, text: impl Into<String>, ttl: Duration, now: Instant) {
        self.push_level_dedup(text, NoticeLevel::Info, ttl, now);
    }

    /// 带语义级别的去重入队。
    pub fn push_level_dedup(
        &mut self,
        text: impl Into<String>,
        level: NoticeLevel,
        ttl: Duration,
        now: Instant,
    ) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        self.advance(now);
        let dup_current = self
            .current
            .as_ref()
            .is_some_and(|(cur, _, cur_lvl)| cur == &text && *cur_lvl == level);
        let dup_last = self
            .pending
            .back()
            .is_some_and(|(last, _, last_lvl)| last == &text && *last_lvl == level);
        if dup_current || dup_last {
            return;
        }
        self.push_level_for(text, level, ttl, now);
    }

    /// 按顺序将多条通知以默认展示时长入队。
    pub fn extend<I>(&mut self, items: I, now: Instant)
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        for item in items {
            self.push(item, now);
        }
    }

    /// 清理已过期的队首通知，返回当前应展示的文本。
    pub fn current(&mut self, now: Instant) -> Option<&str> {
        self.advance(now);
        self.current.as_ref().map(|(text, _, _)| text.as_str())
    }

    /// 清理已过期的队首通知，返回当前应展示的文本与语义级别。
    pub fn current_with_level(&mut self, now: Instant) -> Option<(&str, NoticeLevel)> {
        self.advance(now);
        self.current
            .as_ref()
            .map(|(text, _, level)| (text.as_str(), *level))
    }

    /// 预览前 `max` 条未过期通知（不移除，供叠加层多条堆叠 Toast 渲染）。
    pub fn peek_levels(&mut self, now: Instant, max: usize) -> Vec<(&str, NoticeLevel)> {
        self.advance(now);
        let mut out = Vec::with_capacity(max.min(self.len()));
        if max == 0 {
            return out;
        }
        if let Some((text, _, level)) = &self.current {
            out.push((text.as_str(), *level));
        }
        for (text, _, level) in self.pending.iter().take(max.saturating_sub(out.len())) {
            out.push((text.as_str(), *level));
        }
        out
    }

    /// 取走全部已入队通知（含当前条），用于对接多条堆叠 [`crate::widgets::toast::ToastStack`]。
    pub fn drain_all(&mut self, now: Instant) -> Vec<(String, NoticeLevel, Duration)> {
        self.advance(now);
        let mut out = Vec::with_capacity(self.len());
        if let Some((text, expires_at, level)) = self.current.take() {
            out.push((text, level, expires_at.saturating_duration_since(now)));
        }
        while let Some((text, ttl, level)) = self.pending.pop_front() {
            out.push((text, level, ttl));
        }
        out
    }

    /// 主动关闭当前通知，若队列中还有下一条则立即切换并重新计时。
    pub fn dismiss(&mut self, now: Instant) {
        self.current = self
            .pending
            .pop_front()
            .map(|(text, ttl, level)| (text, now + ttl, level));
    }

    /// 当前队列中剩余通知总数（含正在展示的一条）。
    pub fn len(&self) -> usize {
        usize::from(self.current.is_some()) + self.pending.len()
    }

    /// 等待展示的通知数量（不含正在展示的一条）。
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// 是否没有任何正在展示或等待展示的通知。
    pub fn is_empty(&self) -> bool {
        self.current.is_none() && self.pending.is_empty()
    }

    fn advance(&mut self, now: Instant) {
        while let Some((_, expires_at, _)) = &self.current {
            if now < *expires_at {
                break;
            }
            self.current = self
                .pending
                .pop_front()
                .map(|(text, ttl, level)| (text, now + ttl, level));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_frame_notices_display_in_fifo_order_without_loss() {
        let mut q = NoticeQueue::new();
        let t0 = Instant::now();
        let ttl = Duration::from_secs(3);

        q.push_for("第一条：存档失败", ttl, t0);
        q.push_for("第二条：区域损坏", ttl, t0);
        q.push_for("第三条：背包损坏", ttl, t0);

        assert_eq!(q.len(), 3);
        assert_eq!(q.pending_len(), 2);
        assert_eq!(q.current(t0), Some("第一条：存档失败"));
        assert_eq!(
            q.current(t0 + Duration::from_secs(2)),
            Some("第一条：存档失败")
        );

        let t1 = t0 + Duration::from_secs(3);
        assert_eq!(q.current(t1), Some("第二条：区域损坏"));
        assert_eq!(
            q.current(t1 + Duration::from_secs(2)),
            Some("第二条：区域损坏")
        );

        let t2 = t1 + Duration::from_secs(3);
        assert_eq!(q.current(t2), Some("第三条：背包损坏"));

        let t3 = t2 + Duration::from_secs(3);
        assert_eq!(q.current(t3), None);
        assert!(q.is_empty());
    }

    #[test]
    fn ignores_empty_strings_and_supports_dismiss_and_dedup() {
        let mut q = NoticeQueue::new();
        let t0 = Instant::now();
        let ttl = Duration::from_secs(2);

        q.push_for("", ttl, t0);
        assert!(q.is_empty());

        q.push_dedup("警告 A", ttl, t0);
        q.push_dedup("警告 A", ttl, t0);
        q.push_dedup("警告 B", ttl, t0);
        q.push_dedup("警告 B", ttl, t0);
        assert_eq!(q.len(), 2);
        assert_eq!(q.current(t0), Some("警告 A"));

        q.dismiss(t0 + Duration::from_millis(500));
        assert_eq!(q.current(t0 + Duration::from_millis(500)), Some("警告 B"));
        assert_eq!(q.current(t0 + Duration::from_millis(2499)), Some("警告 B"));
        assert_eq!(q.current(t0 + Duration::from_millis(2500)), None);
    }

    #[test]
    fn extend_enqueues_distinct_and_repeated_messages_losslessly() {
        let mut q = NoticeQueue::new();
        let t0 = Instant::now();
        q.extend(["A", "B", "A"], t0);
        assert_eq!(q.len(), 3);
        assert_eq!(q.current(t0), Some("A"));
        q.dismiss(t0);
        assert_eq!(q.current(t0), Some("B"));
        q.dismiss(t0);
        assert_eq!(q.current(t0), Some("A"));
    }
}
