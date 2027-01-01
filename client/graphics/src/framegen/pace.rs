//! 什么时候值得生成、生成帧隔多久送出。只看真实帧到达的时刻，不碰显卡，也不等待。
mod recovery;
#[cfg(test)]
mod scenarios;

use super::{Mode, State};
use recovery::Recovery;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// 用最近这么多个间隔求平均。
const KEPT: usize = 10;
/// 至少攒够这么多个间隔才开始生成。
const ENOUGH: usize = 4;
/// 间隔超过它算卡顿，之前的间隔全部作废。
const HITCH: Duration = Duration::from_millis(100);
/// 平均间隔长过它（真实帧不足 50）就停止生成：两张真实帧差得太远，算出来的画面错得明显。
const TOO_SLOW: f64 = 1. / 50.;
/// 停止后，平均间隔短过它（真实帧超过 56）才恢复，免得在边界上来回跳。
/// 不设在 60 以上，否则限到 60 帧时永远恢复不了。
const FAST_ENOUGH: f64 = 1. / 56.;
/// 屏幕有上限时只送到它的这么多。留一点空，垂直同步才不会反过来卡住真实帧。
const ROOM: f64 = 0.95;
/// 生成帧提前这么久送出：等待总会略微睡过头。
const EARLY: f64 = 0.0002;

/// 真实帧的节奏。
#[derive(Default)]
pub struct Pace {
    last: Option<Instant>,
    gaps: VecDeque<f64>,
    recovery: Recovery,
    pub mode: Mode,
    /// 每秒最多能显示多少帧（垂直同步下是屏幕刷新率），`None` 不限。
    pub limit: Option<u32>,
    /// 攒够一张的份额才插一张。
    owed: f64,
    state: State,
}

impl Pace {
    /// 记一张真实帧，返回这一帧可生成的张数。`steady` 为假表示画面不连续（传送、换画质）。
    pub fn arrive(&mut self, now: Instant, steady: bool, capacity: usize) -> usize {
        self.note(now, steady);
        let mean = self.mean();
        let spare = self.limit.map_or(capacity as f64, |hz| {
            (f64::from(hz) * ROOM * mean - 1.).clamp(0., capacity as f64)
        });
        self.state = self.judge(now, mean, spare);
        if self.state != State::Running {
            self.owed = 0.;
            return 0;
        }
        // 真实帧一张不少地送，刷新空位不足一张时攒到下一帧。
        self.owed += spare;
        let due = (self.owed.floor() as usize).min(capacity);
        self.owed -= due as f64;
        if self.mode == Mode::Always {
            due
        } else {
            // 恢复期不用的整数配额直接丢弃，不能积成下一帧的负担。
            self.recovery.budget(now, due)
        }
    }

    /// 最近一张真实帧的判断。
    pub fn state(&self) -> State {
        self.state
    }

    fn note(&mut self, now: Instant, steady: bool) {
        let gap = self.last.replace(now).map(|l| now - l);
        match gap {
            Some(gap) if steady && (gap < HITCH || self.mode == Mode::Always) => {
                if self.gaps.len() == KEPT {
                    self.gaps.pop_front();
                }
                self.gaps.push_back(gap.as_secs_f64());
            }
            _ => self.gaps.clear(),
        }
    }

    fn judge(&mut self, now: Instant, mean: f64, spare: f64) -> State {
        if self.mode != Mode::Auto || self.gaps.len() < ENOUGH {
            self.recovery.interrupt();
        }
        if self.mode == Mode::Paused {
            return State::Paused;
        }
        if self.gaps.len() < ENOUGH {
            return State::Starting;
        }
        if spare == 0. {
            self.recovery.interrupt();
            return State::Full;
        }
        if self.mode == Mode::Always {
            return State::Running;
        }
        let recent = self.gaps[self.gaps.len() - 1];
        let limit = if self.recovery.active() {
            TOO_SLOW
        } else {
            FAST_ENOUGH
        };
        if mean > limit {
            self.recovery.slow(now);
            State::Slow
        } else if self.recovery.ready(now, mean, recent, spare) {
            State::Running
        } else {
            State::Struggling
        }
    }

    fn mean(&self) -> f64 {
        self.gaps.iter().sum::<f64>() / self.gaps.len().max(1) as f64
    }

    /// 真实帧送出后隔多久送生成帧。间隔不稳时略微提前，免得挤到下一张真实帧。
    pub fn half(&self) -> Option<Duration> {
        if self.gaps.len() < ENOUGH {
            return None;
        }
        let mean = self.mean();
        let spread = self.gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>();
        let spread = (spread / self.gaps.len() as f64).sqrt();
        let half = mean / 2. - spread * 0.1 - EARLY;
        Some(Duration::from_secs_f64(half.max(0.)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 按给定间隔（毫秒）送帧，返回每帧是否生成。
    fn run(pace: &mut Pace, now: &mut Instant, gaps: &[f64]) -> Vec<bool> {
        gaps.iter()
            .map(|ms| {
                *now += Duration::from_secs_f64(ms / 1000.);
                pace.arrive(*now, true, 1) != 0
            })
            .collect()
    }

    #[test]
    fn a_screen_limit_fills_the_gaps_without_holding_real_frames_back() {
        let made = |hz, ms: f64| {
            let (mut p, mut now) = (Pace::default(), Instant::now());
            p.limit = hz;
            run(&mut p, &mut now, &[ms; 8]);
            let n = run(&mut p, &mut now, &[ms; 1000]);
            (n.iter().filter(|&&m| m).count(), p.state())
        };
        assert_eq!(made(None, 5.).0, 1000, "不限时每张都插");
        assert_eq!(made(Some(180), 12.5).0, 1000, "80 帧翻倍也装得下");
        // 130 帧配 180 赫兹：插到 171，每张真实帧分到约 0.315 张。
        let (some, state) = made(Some(180), 1000. / 130.);
        assert!((310..=320).contains(&some), "{some}");
        assert_eq!(state, State::Running);
        assert_eq!(made(Some(144), 6.), (0, State::Full));
    }

    #[test]
    fn multiple_frames_share_the_refresh_budget_and_cut_guard() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        let mut step = |p: &mut Pace, steady| {
            now += Duration::from_millis(10);
            p.arrive(now, steady, 3)
        };
        for _ in 0..4 {
            assert_eq!(step(&mut p, true), 0);
        }
        assert_eq!(step(&mut p, true), 3);
        p.limit = Some(250);
        // 每秒 100 张真实帧，刷新预算 237.5，每张还可以分到 1.375 张。
        let count: usize = (0..80).map(|_| step(&mut p, true)).sum();
        assert!((109..=110).contains(&count));
        p.limit = Some(100);
        assert_eq!(step(&mut p, true), 0);
        assert_eq!(p.state(), State::Full);
        p.limit = None;
        assert_eq!(step(&mut p, false), 0);
        assert_eq!(step(&mut p, true), 0);
    }

    #[test]
    fn waits_for_a_steady_rate_then_aims_for_the_middle() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        let made = run(&mut p, &mut now, &[10.; 8]);
        assert_eq!(made, [false, false, false, false, true, true, true, true]);
        let half = p.half().unwrap().as_secs_f64() * 1000.;
        assert!((half - 4.8).abs() < 0.01, "{half}");
    }

    #[test]
    fn a_hitch_or_a_cut_starts_over() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        run(&mut p, &mut now, &[10.; 8]);
        assert_eq!(run(&mut p, &mut now, &[150., 10.]), [false, false]);
        assert!(p.half().is_none());
        assert!(run(&mut p, &mut now, &[10.; 4])[3]);
        assert!(p.arrive(now + Duration::from_millis(10), false, 1) == 0);
    }

    #[test]
    fn slow_frames_switch_it_off_with_some_slack() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        let last = |v: Vec<bool>| *v.last().unwrap();
        assert!(last(run(&mut p, &mut now, &[16.7; 400])), "60 帧要能开");
        assert!(
            last(run(&mut p, &mut now, &[19.; 20])),
            "略低于 56 帧仍开着"
        );
        assert!(!last(run(&mut p, &mut now, &[25.; 20])));
        assert_eq!(p.state(), State::Slow);
        assert!(
            !last(run(&mut p, &mut now, &[19.; 20])),
            "没回到 56 帧不恢复"
        );
        assert!(last(run(&mut p, &mut now, &[12.; 20])));
    }

    #[test]
    fn a_check_can_ask_for_every_frame_however_slow() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        p.mode = Mode::Always;
        let made = run(&mut p, &mut now, &[120.; 8]);
        assert_eq!(made[4..], [true; 4]);
        assert!(p.half().is_some());
    }

    #[test]
    fn a_pause_resumes_at_once() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        run(&mut p, &mut now, &[10.; 8]);
        p.mode = Mode::Paused;
        assert_eq!(run(&mut p, &mut now, &[10.; 8]), [false; 8]);
        assert_eq!(p.state(), State::Paused);
        p.mode = Mode::Auto;
        assert_eq!(run(&mut p, &mut now, &[10.; 2]), [true; 2], "不当成撑不住");
    }

    #[test]
    fn giving_up_quickly_waits_longer_each_time() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        let mut waits = Vec::new();
        for _ in 0..3 {
            // 60 赫兹垂直同步：一打开真实帧就减半。
            while p.arrive(now, true, 1) == 0 {
                now += Duration::from_micros(16_667);
            }
            run(&mut p, &mut now, &[33.3; 20]);
            let stopped = now;
            run(&mut p, &mut now, &[16.667; 20]);
            assert_eq!(p.state(), State::Struggling);
            while p.arrive(now, true, 1) == 0 {
                now += Duration::from_micros(16_667);
            }
            waits.push((now - stopped).as_secs());
            run(&mut p, &mut now, &[33.3; 20]);
        }
        assert!(waits.windows(2).all(|w| w[1] > w[0]), "{waits:?}");
        assert!(waits[0] >= 9, "{waits:?}");
    }
}
