//! 路径记录器的时间戳与可选确定性虚拟游戏时钟。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 可选的确定性虚拟游戏时钟（毫秒），默认关闭。
///
/// 仅用于本地进程内无头会话；启用后路径节流、步龄（`age_ms`）与速度推导全部读取
/// 单调递增的游戏时间毫秒，桌面端与远程联机客户端保持原有墙钟行为。
#[derive(Debug, Default)]
pub(crate) struct VirtualClock {
    enabled: AtomicBool,
    now_ms: AtomicU64,
}

impl VirtualClock {
    /// 创建默认状态的虚拟时钟句柄。
    pub(crate) fn new(enabled: bool) -> Arc<Self> {
        Arc::new(Self {
            enabled: AtomicBool::new(enabled),
            now_ms: AtomicU64::new(0),
        })
    }

    /// 当前是否启用了虚拟时钟。
    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    /// 开关虚拟时钟。
    pub(crate) fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
    }

    /// 当前虚拟游戏时间（毫秒）。
    pub(crate) fn now_ms(&self) -> u64 {
        self.now_ms.load(Ordering::Acquire)
    }

    /// 将虚拟游戏时间推进 `dt_ms` 毫秒，返回推进后的时刻。
    pub(crate) fn advance_ms(&self, dt_ms: u64) -> u64 {
        self.now_ms
            .fetch_add(dt_ms, Ordering::AcqRel)
            .saturating_add(dt_ms)
    }

    /// 采下当前时间戳：启用虚拟时钟时取游戏毫秒，否则取墙钟 [`Instant`]。
    pub(crate) fn mark(&self) -> Mark {
        if self.is_enabled() {
            Mark::Virtual(self.now_ms())
        } else {
            Mark::Wall(Instant::now())
        }
    }
}

/// 路径步时间戳：墙钟 [`Instant`] 或虚拟游戏时间毫秒。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Wall(Instant),
    Virtual(u64),
}

impl Mark {
    /// 两个时间戳是否属于同一时钟域。
    pub(crate) fn same_domain(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Wall(_), Self::Wall(_)) | (Self::Virtual(_), Self::Virtual(_))
        )
    }

    /// 计算 `self` 相对更早的 `earlier` 经过的时长；跨时钟域时返回零。
    pub(crate) fn duration_since(self, earlier: Self) -> Duration {
        match (self, earlier) {
            (Self::Wall(now), Self::Wall(prev)) => now.saturating_duration_since(prev),
            (Self::Virtual(now), Self::Virtual(prev)) => {
                Duration::from_millis(now.saturating_sub(prev))
            }
            _ => Duration::ZERO,
        }
    }

    /// 计算步子发出时的 `age_ms`（夹紧至 `max_ms`）。
    pub(crate) fn age_ms(self, clock: Option<&VirtualClock>, max_ms: u32) -> u32 {
        let raw = match self {
            Self::Wall(at) => at.elapsed().as_millis(),
            Self::Virtual(at) => clock
                .map(|c| c.now_ms().saturating_sub(at))
                .unwrap_or_default()
                .into(),
        };
        raw.min(max_ms.into()) as u32
    }
}
