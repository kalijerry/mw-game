//! 自动渲染比例的确定性单元测试：覆盖负载交替、临界震荡、样本拒绝、冷却退避与切场重建次数。

use super::*;

const HD: [u32; 2] = [1920, 1080];
const UHD: [u32; 2] = [3840, 2160];
/// 对应渲染器 `Stage::outgrown` 使用的 200ms 比例停稳延迟。
const SETTLE: Duration = Duration::from_millis(200);

struct Run {
    auto: AutoScale,
    size: [u32; 2],
    tier: Tier,
    now: Instant,
    changes: Vec<u8>,
    applied: [u32; 2],
    pending: Option<([u32; 2], Instant)>,
    rebuilds: usize,
}

impl Run {
    fn new(size: [u32; 2], tier: Tier) -> Self {
        let mut auto = AutoScale::default();
        let start = auto.choose(size, tier, true);
        let applied = scaled(size, start);
        Self {
            auto,
            size,
            tier,
            now: Instant::now(),
            changes: Vec::new(),
            applied,
            pending: None,
            rebuilds: 0,
        }
    }

    fn hd() -> Self {
        let r = Self::new(HD, Tier::High);
        assert_eq!(r.auto.expected, HD);
        r
    }

    fn frame(&mut self, render: [u32; 2], dim: &str, ms: Option<f32>) {
        self.now += Duration::from_millis(20);
        if self.auto.observe(self.now, render, dim, ms) {
            self.changes
                .push(self.auto.choose(self.size, self.tier, true));
        }
    }

    fn run(&mut self, n: usize, ms: f32) {
        self.run_dim(n, "a", ms);
    }

    fn run_dim(&mut self, n: usize, dim: &str, ms: f32) {
        for i in 0..n {
            let render = self.auto.expected;
            self.frame(render, dim, Some(ms + (i % 2) as f32 * 0.01));
        }
    }

    /// 模拟渲染器 200ms `Settle` 延迟，统计实际会触发贴图重建的有效尺寸变化次数。
    fn settled_frame(&mut self, dim: &str, ms: f32) {
        self.now += Duration::from_millis(20);
        if let Some((target, since)) = self.pending {
            if self.now.duration_since(since) >= SETTLE {
                self.applied = target;
                self.pending = None;
                self.rebuilds += 1;
            }
        }
        if self.auto.observe(self.now, self.applied, dim, Some(ms)) {
            let next = self.auto.choose(self.size, self.tier, true);
            self.changes.push(next);
            let target = scaled(self.size, next);
            self.pending = (target != self.applied).then_some((target, self.now));
        }
    }

    fn run_settled(&mut self, n: usize, dim: &str, ms: f32) {
        for i in 0..n {
            self.settled_frame(dim, ms + (i % 2) as f32 * 0.01);
        }
    }
}

#[test]
fn settings_and_window_changes_do_not_carry_votes() {
    let mut r = Run::hd();
    r.run(60, 18.);
    assert_eq!(r.auto.choose(HD, Tier::High, false), 100);
    r.run(300, 18.);
    assert_eq!(r.auto.choose(HD, Tier::High, true), 100);
    r.run(30, 18.);
    assert!(r.changes.is_empty());
    assert_eq!(r.auto.choose(UHD, Tier::Top, true), 67);
    assert_eq!(r.auto.choose(UHD, Tier::High, false), 100);
    assert_eq!(r.auto.choose(UHD, Tier::Baseline, true), 100);
    r.run(300, 18.);
    assert!(r.changes.is_empty());
    assert_eq!(r.auto.choose([160, 160], Tier::High, true), 100);
    assert_eq!(r.auto.choose([190, 190], Tier::High, true), 100);
    r.run(300, 18.);
    assert!(r.changes.is_empty());
    assert_eq!(r.auto.choose([191, 191], Tier::High, true), 100);
    assert_eq!(r.auto.expected, [191, 191]);
}

#[test]
fn waits_for_render_then_recovers_one_step_at_a_time() {
    let mut r = Run::hd();
    r.run(70, 18.);
    assert_eq!(r.changes, [80]);
    for i in 0..250 {
        r.frame(HD, "a", Some(18. + (i % 2) as f32));
    }
    assert_eq!(r.changes, [80]);
    r.run(300, 18.);
    r.run(200, 10.);
    assert_eq!(r.changes, [80, 67]);
    r.run(400, 5.);
    assert_eq!(r.changes, [80, 67, 80, 100]);
}

#[test]
fn ignores_loading_spikes_stale_readings_and_interrupted_runs() {
    let mut r = Run::hd();
    r.run(24, 45.);
    for _ in 0..900 {
        r.frame(HD, "a", Some(18.));
    }
    for ms in [
        None,
        Some(0.),
        Some(-0.),
        Some(-1.),
        Some(f32::NAN),
        Some(f32::INFINITY),
        Some(f32::NEG_INFINITY),
        Some(100.),
        Some(150.),
    ] {
        r.run(58, 20.);
        r.frame(HD, "a", ms);
    }
    r.run(58, 20.);
    r.now += Duration::from_secs(2);
    for _ in 0..6 {
        r.run(55, 20.);
        r.now += Duration::from_millis(500);
    }
    r.run(58, 20.);
    r.frame(HD, "b", Some(20.));
    r.run(58, 20.);
    for _ in 0..300 {
        r.frame(HD, "a", Some(11.9));
        r.frame(HD, "a", Some(12.1));
    }
    for _ in 0..300 {
        r.frame(HD, "a", Some(12.0));
        r.frame(HD, "a", Some(12.01));
    }
    assert!(r.changes.is_empty());
}

#[test]
fn alternating_short_and_long_loads_step_and_recover() {
    let mut r = Run::hd();
    for _ in 0..6 {
        r.run_settled(20, "a", 18.);
        r.run_settled(40, "a", 6.);
    }
    assert!(r.changes.is_empty());
    assert_eq!(r.rebuilds, 0);

    r.run_settled(320, "a", 18.);
    assert_eq!(r.changes, [80, 67]);
    assert_eq!(r.rebuilds, 2);

    r.run_settled(20, "a", 18.);
    r.run_settled(500, "a", 5.);
    assert_eq!(r.changes, [80, 67, 80, 100]);
    assert_eq!(r.rebuilds, 4);
}

#[test]
fn hysteresis_ignores_two_to_one_but_responds_to_sustained_majority() {
    let mut r = Run::hd();
    for i in 0..400 {
        let ms = if i % 3 == 2 { 11.5 } else { 12.5 };
        r.frame(HD, "a", Some(ms + (i % 2) as f32 * 0.01));
    }
    assert!(r.changes.is_empty());

    for i in 0..250 {
        let ms = if i % 4 == 3 { 11.5 } else { 12.5 };
        r.frame(HD, "a", Some(ms + (i % 2) as f32 * 0.01));
    }
    assert_eq!(r.changes, [80]);
}

#[test]
fn a_failed_promotion_backs_off_until_retry_window_expires() {
    let mut r = Run::hd();
    for i in 0..1200 {
        let ms = if r.applied == HD { 18. } else { 6. };
        r.settled_frame("a", ms + (i % 2) as f32 * 0.01);
    }
    assert_eq!(r.changes, [80, 100, 80]);
    assert_eq!(r.rebuilds, 3);
    assert!(r.auto.retry[0].is_some());

    // 45s 退避窗口内不提前重试；过期后再试一次仍回退到 80%。
    for i in 0..2000 {
        let ms = if r.applied == HD { 18. } else { 6. };
        r.settled_frame("a", ms + (i % 2) as f32 * 0.01);
    }
    assert_eq!(r.changes, [80, 100, 80, 100, 80]);
    assert_eq!(r.rebuilds, 5);
}

#[test]
fn dimension_switch_clears_retry_backoff_and_recovers_step_by_step() {
    let mut r = Run::new(UHD, Tier::High);
    assert_eq!(r.auto.expected, scaled(UHD, 67));
    for i in 0..500 {
        let ms = if r.applied == scaled(UHD, 67) {
            6.
        } else {
            18.
        };
        r.settled_frame("a", ms + (i % 2) as f32 * 0.01);
    }
    assert_eq!(r.changes, [80, 67]);
    assert_eq!(r.rebuilds, 2);
    assert!(r.auto.retry[1].is_some());

    // 同一维度内受退避阈值约束保持在 67%。
    r.run_settled(300, "a", 6.);
    assert_eq!(r.changes, [80, 67]);

    // 切到新维度后清掉旧退避与历史，从当前比例逐档恢复而非直跳原生。
    r.run_settled(500, "b", 6.);
    assert_eq!(r.changes, [80, 67, 80, 100]);
    assert_eq!(r.rebuilds, 4);
    assert_eq!(r.auto.retry, [None, None]);
}

#[test]
fn interrupted_promotion_does_not_back_off_after_a_load_change() {
    for paused in [true, false] {
        let mut r = Run::new(UHD, Tier::High);
        r.run_settled(170, "a", 6.);
        assert_eq!(r.changes, [80]);
        if paused {
            r.frame(r.applied, "a", None);
        } else {
            r.now += SAMPLE_GAP;
        }

        r.run_settled(90, "a", 18.);
        assert_eq!(r.changes, [80, 67]);
        assert!(r.auto.retry[1].is_none());

        r.run_settled(170, "a", 6.);
        assert_eq!(r.changes, [80, 67, 80]);
    }
}

#[test]
fn stale_gap_of_250ms_resets_warmup_without_voting() {
    let mut r = Run::hd();
    // 240ms 间隔未满 250ms，保留已有采样进度并正常降档。
    r.run(58, 20.);
    r.now += Duration::from_millis(220);
    r.run(15, 20.);
    assert_eq!(r.changes, [80]);

    // 250ms 停顿（总间隔 = frame 20ms + 230ms）会重做预热，不会沿用之前累计的慢帧票。
    let mut r = Run::hd();
    r.run(58, 20.);
    r.now += Duration::from_millis(230);
    r.run(20, 20.);
    assert!(r.changes.is_empty());
}
