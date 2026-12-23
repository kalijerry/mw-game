//! 本机推算的服务端游戏时间。
//!
//! 服务端忙时游戏时间走得比真实时间慢，按一倍速推算会越跑越前，再猛地跳回去，
//! 环上的人就被甩开。所以快慢也照最近几次校对估。
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// 差得比这多就直接跳到新的时间，毫秒。
const JUMP_MS: f64 = 1000.0;
/// 每次校对改掉多少误差。网络有快有慢，不全信一次的结果。
const TRUST: f64 = 0.5;
/// 误差在这么长时间里慢慢改完，毫秒。改完之前时间一直往前走，环不会倒转。
const SPREAD_MS: f64 = 500.0;
/// 用多久以内的校对估快慢。
const WINDOW: Duration = Duration::from_secs(3);
/// 校对隔得比这近时估不准快慢，沿用原来的。
const LEAST: Duration = Duration::from_millis(800);

/// 服务端的游戏时间，两次校对之间按估出的快慢往下算，拒收过期回退帧以免站体倒转。
#[derive(Default)]
pub(in crate::spaces) struct Clock {
    anchor: Option<Anchor>,
    /// 最近几次校对：到达时刻和服务端时间。
    told: VecDeque<(Instant, u64)>,
}

#[derive(Clone, Copy)]
struct Anchor {
    at: Instant,
    ms: f64,
    /// 真实时间过一毫秒，游戏时间走多少毫秒。
    rate: f64,
    /// 还要慢慢补上的误差，毫秒。
    fix: f64,
}

impl Clock {
    /// 仅当 `server_ms` 不早于已采纳的权威时刻时校对；返回是否采纳。
    pub(super) fn sync(&mut self, server_ms: u64, received: Instant) -> bool {
        if self.told.back().is_some_and(|&(_, prev)| server_ms < prev) {
            return false;
        }
        self.remember(server_ms, received);
        let told = server_ms as f64;
        let rate = (self.rate()).or(self.anchor.map(|a| a.rate)).unwrap_or(1.0);
        let shown = self.anchor.map(|a| a.show(received));
        let (ms, fix) = match shown {
            // 补误差最多让时间停住，不倒退。
            Some(shown) if (told - shown).abs() < JUMP_MS => {
                (shown, ((told - shown) * TRUST).max(-rate * SPREAD_MS + 1.0))
            }
            _ => (told, 0.0),
        };
        self.anchor = Some(Anchor {
            at: received,
            ms,
            rate,
            fix,
        });
        true
    }

    pub(super) fn show(&self, now: Instant) -> u64 {
        self.anchor.map_or(0, |a| a.show(now) as u64)
    }

    fn remember(&mut self, server_ms: u64, received: Instant) {
        // 比真实时间多走一大截是跳过去的（睡觉过夜），不是走出来的，不拿来估快慢。
        if self.told.back().is_some_and(|&(at, prev)| {
            let gone = received.saturating_duration_since(at).as_millis() as f64;
            (server_ms - prev) as f64 > gone + JUMP_MS
        }) {
            self.told.clear();
        }
        self.told.push_back((received, server_ms));
        while (self.told.front())
            .is_some_and(|&(at, _)| received.saturating_duration_since(at) > WINDOW)
            && self.told.len() > 2
        {
            self.told.pop_front();
        }
    }

    /// 服务端掉了拍子不会追赶，所以最快就是一倍速。
    fn rate(&self) -> Option<f64> {
        let (&(from, first), &(to, last)) = (self.told.front()?, self.told.back()?);
        let gone = to.saturating_duration_since(from);
        let went = (last - first) as f64 / (gone.as_secs_f64() * 1000.0);
        (gone >= LEAST).then(|| went.clamp(0.05, 1.0))
    }
}

impl Anchor {
    fn show(&self, now: Instant) -> f64 {
        let gone = now.saturating_duration_since(self.at).as_secs_f64() * 1000.0;
        self.ms + gone * self.rate + self.fix * (gone / SPREAD_MS).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_the_pace_of_a_busy_server() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut clock = Clock::default();
        clock.sync(50_000, at(0));
        // 服务端只走得动三分之一，每 600 毫秒校对一次。
        let mut last = 0;
        for ms in (0..12_000).step_by(20) {
            let server = 50_000 + ms / 3;
            if ms % 600 == 0 {
                assert!(clock.sync(server, at(ms)));
            }
            let now = clock.show(at(ms));
            assert!(now >= last, "{ms} 倒退");
            last = now;
            if ms > 6_000 {
                assert!(now.abs_diff(server) < 60, "{ms}：{now} 和 {server}");
            }
        }
        // 缓过来以后又跟上一倍速。
        for ms in (12_000..24_000).step_by(20) {
            let server = 54_000 + (ms - 12_000);
            if ms % 600 == 0 {
                assert!(clock.sync(server, at(ms)));
            }
            if ms > 18_000 {
                assert!(clock.show(at(ms)).abs_diff(server) < 60, "{ms}");
            }
        }
    }
}
