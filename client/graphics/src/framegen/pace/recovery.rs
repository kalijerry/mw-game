//! 自动插帧只把实际分配过生成帧的连续区间算作一次尝试。
use std::time::{Duration, Instant};

/// 刚开始插帧就跌破下限，可能是多送的画面占掉了真实帧的位置。
const SHORT: Duration = Duration::from_secs(5);
const FIRST: Duration = Duration::from_secs(10);
const MAX: Duration = Duration::from_secs(600);
/// 高于恢复线一截，且连续半秒都留有刷新余量，才允许首次等待提前结束。
const STABLE: Duration = Duration::from_millis(500);
const QUICK: f64 = 1. / 70.;

#[derive(Default)]
pub(super) struct Recovery {
    /// 从第一次分配份额开始计时。只攒份额或屏幕已满时不计。
    started: Option<Instant>,
    /// 上次失败的重试时刻和等待长度。
    retry: Option<(Instant, Duration)>,
    stable: Option<Instant>,
}

impl Recovery {
    pub fn active(&self) -> bool {
        self.started.is_some()
    }

    /// 断流、屏幕已满或缺少运动时，不把后面的慢帧归因于插帧。
    pub fn interrupt(&mut self) {
        self.started = None;
        self.stable = None;
    }

    pub fn slow(&mut self, now: Instant) {
        self.stable = None;
        if let Some(start) = self.started.take() {
            self.retry = (now - start < SHORT).then(|| {
                let wait = self.retry.map_or(FIRST, |(_, last)| (last * 2).min(MAX));
                (now + wait, wait)
            });
        }
    }

    /// 等待期间只在第一次退避允许提前试一次。再次失速，完整等待翻倍后的时长。
    pub fn ready(&mut self, now: Instant, mean: f64, recent: f64, spare: f64) -> bool {
        let Some((until, wait)) = self.retry else {
            return true;
        };
        if let Some(start) = self.started {
            if now - start >= SHORT {
                self.retry = None;
            }
            return true;
        }
        if now >= until {
            return true;
        }
        if wait != FIRST || mean > QUICK || recent > super::FAST_ENOUGH || spare < 0.25 {
            self.stable = None;
            return false;
        }
        now - *self.stable.get_or_insert(now) >= STABLE
    }

    /// 初次恢复只插一张，避免多帧外推一下子耗尽余量。
    pub fn budget(&mut self, now: Instant, due: usize) -> usize {
        if due == 0 {
            return 0;
        }
        let start = *self.started.get_or_insert(now);
        if self.retry.is_some() && now - start < STABLE {
            due.min(1)
        } else {
            due
        }
    }
}
