//! 自动模式的帧间隔回放。用真实帧到达时刻推算，不依赖操作系统唤醒精度。
use super::{Instant, Mode, Pace, State};
use std::time::Duration;

const FAST: u64 = 12_500; // 80 帧
const LOW: u64 = 25_000; // 40 帧

struct Replay {
    pace: Pace,
    now: Instant,
}

impl Replay {
    fn new(limit: Option<u32>) -> Self {
        Self {
            pace: Pace {
                limit,
                ..Pace::default()
            },
            now: Instant::now(),
        }
    }

    fn step(&mut self, micros: u64) -> usize {
        self.now += Duration::from_micros(micros);
        self.pace.arrive(self.now, true, 3)
    }

    fn play(&mut self, frames: usize, micros: u64) -> usize {
        (0..frames).map(|_| self.step(micros)).sum()
    }

    fn dip(&mut self) {
        assert!(self.play(20, FAST) > 0);
        self.play(10, LOW);
        assert_eq!(self.pace.state(), State::Slow);
    }
}

#[test]
fn a_fast_recovery_starts_with_one_and_restores_the_selected_factor() {
    let mut r = Replay::new(None);
    r.dip();
    // 第 9 个快间隔后，十帧均值降至 13.75 ms，再连续 40 个间隔恰好半秒。
    assert_eq!(r.play(48, FAST), 0);
    assert_eq!(r.pace.state(), State::Struggling);
    assert_eq!(r.step(FAST), 1);
    assert_eq!(r.play(39, FAST), 39);
    assert_eq!(r.step(FAST), 3);
}

#[test]
fn a_failed_probe_must_serve_the_next_backoff_in_full() {
    let mut r = Replay::new(Some(144));
    r.dip();
    assert!((1..=32).contains(&r.play(80, FAST)));
    r.play(10, LOW);
    // 80 帧持续 19 秒仍不能提早重试，下一秒常规重试才能通过。
    assert_eq!(r.play(19 * 80, FAST), 0);
    assert_eq!(r.pace.state(), State::Struggling);
    assert!(r.play(80, FAST) > 0);
}

#[test]
fn no_generation_means_no_penalty() {
    let mut r = Replay::new(Some(60));
    assert_eq!(r.play(20, FAST), 0);
    assert_eq!(r.pace.state(), State::Full);
    assert_eq!(r.play(12, LOW), 0);
    r.pace.limit = Some(144);
    assert!(r.play(16, FAST) > 0);

    // 中断（例如丢失运动信息）后，之前的生成不再计入新一段。
    assert_eq!(r.pace.arrive(r.now, false, 0), 0);
    assert_eq!(r.play(12, LOW), 0);
    assert!(r.play(16, FAST) > 0);
}

#[test]
fn an_early_retry_needs_both_continuity_and_refresh_room() {
    let mut r = Replay::new(Some(144));
    r.dip();
    r.pace.limit = Some(90); // 85.5 帧的预算，只余 5.5 帧。
    assert_eq!(r.play(120, FAST), 0);
    r.pace.limit = Some(60);
    assert_eq!(r.step(FAST), 0);
    assert_eq!(r.pace.state(), State::Full);
    r.pace.limit = Some(144);
    for gap in [20_000, 120_000] {
        assert_eq!(r.play(36, FAST), 0);
        assert_eq!(r.step(gap), 0);
    }
    assert_eq!(r.play(36, FAST), 0);
    assert_eq!(r.pace.arrive(r.now, false, 3), 0);
    assert_eq!(r.play(36, FAST), 0);
    assert!(r.play(12, FAST) > 0);
}

#[test]
fn test_lock_bypasses_recovery_but_not_a_cut_or_the_refresh_budget() {
    let mut r = Replay::new(Some(144));
    r.dip();
    r.pace.mode = Mode::Always;
    assert_eq!(r.pace.arrive(r.now, false, 3), 0);
    assert_eq!(r.play(3, LOW), 0);
    // 每秒 40 张真实帧，144 赫兹留 5% 空位，第一张最多插两张。
    assert_eq!(r.step(LOW), 2);
}
