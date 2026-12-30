//! 用固定时间间隔核对自动降档、冷却与逐档恢复。

use super::*;

const SIZE: [u32; 2] = [1920, 1080];
const STEP: Duration = Duration::from_millis(100);

struct Play {
    mobile: MobileScale,
    start: Instant,
    frame: u32,
    render: [u32; 2],
    scale: u8,
}

impl Play {
    fn new() -> Self {
        let mut mobile = MobileScale::default();
        let scale = mobile.choose(SIZE, Tier::Baseline, true);
        Self {
            mobile,
            start: Instant::now(),
            frame: 0,
            render: scaled(SIZE, scale),
            scale,
        }
    }

    fn sample(&mut self, ms: Option<f32>) -> bool {
        self.frame += 1;
        let now = self.start + STEP * self.frame;
        if !self.mobile.observe(now, self.render, "home", ms) {
            return false;
        }
        self.scale = self.mobile.choose(SIZE, Tier::Baseline, true);
        self.render = scaled(SIZE, self.scale);
        true
    }

    fn burst(&mut self, frames: u32, ms: f32) -> u32 {
        (0..frames)
            .filter(|frame| self.sample(Some(ms + (*frame % 2) as f32 * 0.1)))
            .count() as u32
    }
}

#[test]
fn only_sustained_load_steps_down_with_cooldown_and_a_floor() {
    let mut play = Play::new();
    assert_eq!(play.scale, 67);
    assert_eq!(play.burst(30, 31.), 0);
    assert!(!play.sample(Some(23.)));
    assert_eq!(play.burst(25, 31.), 0);
    assert_eq!(play.burst(12, 31.), 1);
    assert_eq!(play.scale, 60);
    assert_eq!(play.burst(70, 31.), 0);
    assert_eq!(play.burst(20, 31.), 1);
    assert_eq!(play.scale, 50);
    assert_eq!(play.burst(200, 31.), 0);
}

#[test]
fn recovery_waits_for_continuous_headroom_and_restores_one_step() {
    let mut play = Play::new();
    assert_eq!(play.burst(45, 31.), 1);
    assert_eq!(play.scale, 60);
    assert_eq!(play.burst(170, 8.), 0);
    assert!(!play.sample(Some(20.)));
    assert_eq!(play.burst(140, 8.), 0);
    assert_eq!(play.burst(20, 8.), 1);
    assert_eq!(play.scale, 67);
    assert_eq!(play.burst(200, 8.), 0);
}

#[test]
fn missing_stale_or_mismatched_samples_do_not_carry_a_trend() {
    let mut play = Play::new();
    assert_eq!(play.burst(37, 31.), 0);
    for _ in 0..50 {
        assert!(!play.sample(Some(31.)));
    }
    assert_eq!(play.burst(33, 31.), 0);
    play.render = SIZE;
    assert!(!play.sample(Some(31.)));
    play.render = scaled(SIZE, play.scale);
    assert_eq!(play.burst(33, 31.), 0);
    assert!(!play.sample(None));
    assert_eq!(play.burst(33, 31.), 0);
    assert!(!play.sample(Some(f32::INFINITY)));
    play.mobile.reset_observation();
    assert_eq!(play.burst(33, 31.), 0);
    assert_eq!(play.scale, 67);
}

#[test]
fn disabling_auto_discards_state_and_tiny_windows_keep_native_pixels() {
    let mut play = Play::new();
    assert_eq!(play.burst(45, 31.), 1);
    let mobile = &mut play.mobile;
    assert_eq!(mobile.choose(SIZE, Tier::Baseline, false), 100);
    assert_eq!(mobile.choose(SIZE, Tier::Baseline, true), 67);
    assert_eq!(mobile.choose([254; 2], Tier::Baseline, true), 100);
}
