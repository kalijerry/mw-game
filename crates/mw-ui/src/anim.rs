//! 轻量纯客户端视觉动效通道：阻尼插值、告警呼吸与「减弱动态效果」支持。
//!
//! 本模块不读取系统墙钟（`Instant::now`/`SystemTime::now`）、不创建线程，
//! 仅消费宿主通过 [`crate::input::UiEvent::Tick`] 传入的帧间隔 `dt` 推进视觉插值，
//! 严禁写入模拟状态或影响存档确定性。

use crate::input::clamp_dt;

/// 按压反馈时长（60ms）。
pub const PRESS_DURATION: f32 = 0.060;
/// 悬停与焦点过渡时长（90ms）。
pub const HOVER_DURATION: f32 = 0.090;
/// 面板淡入/退场时长（140ms）。
pub const PANEL_DURATION: f32 = 0.140;
/// 面板入场微位移基准（4px）。
pub const PANEL_SLIDE_OFFSET: f32 = 4.0;
/// 数值/进度条阻尼追随时长（180ms）。
pub const VALUE_DURATION: f32 = 0.180;
/// 告警呼吸完整周期（1.2s）。
pub const ALERT_PERIOD: f32 = 1.2;
/// 认为插值已归位静止的误差阈值，归位后可让下游 `PaintCache` 恢复零重建。
pub const SETTLE_EPSILON: f32 = 1e-3;

/// 单个标量视觉插值通道（带指数阻尼与归位静止判定）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    current: f32,
    target: f32,
    duration: f32,
}

impl Tween {
    /// 以初始值与特征时长（秒）构造插值器。
    pub const fn new(initial: f32, duration: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            duration,
        }
    }

    /// 设定目标值。
    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    /// 立刻贴合到指定值并清除未归位状态。
    pub fn snap(&mut self, value: f32) {
        if value.is_finite() {
            self.current = value;
            self.target = value;
        }
    }

    /// 返回当前插值结果。
    pub const fn value(&self) -> f32 {
        self.current
    }

    /// 返回目标值。
    pub const fn target(&self) -> f32 {
        self.target
    }

    /// 是否仍在过渡中（未归位）。
    pub fn is_settling(&self) -> bool {
        (self.current - self.target).abs() > SETTLE_EPSILON
    }

    /// 推进一帧；返回本帧是否产生视觉变化（供下游判断是否需要重绘）。
    ///
    /// 当 `reduced_motion` 为真时单步直接收敛到目标值，不再持续产生脏标记。
    pub fn step(&mut self, dt: f32, reduced_motion: bool) -> bool {
        if !self.is_settling() {
            self.current = self.target;
            return false;
        }
        let dt = clamp_dt(dt);
        if reduced_motion || self.duration <= 0.0 {
            self.current = self.target;
            return true;
        }
        if dt <= 0.0 {
            return false;
        }
        // 指数阻尼：在 `duration` 时间内完成约 95% 过渡（e^-3 ≈ 0.0498）。
        let factor = 1.0 - (-3.0 * dt / self.duration).exp();
        self.current += (self.target - self.current) * factor;
        if (self.current - self.target).abs() <= SETTLE_EPSILON {
            self.current = self.target;
        }
        true
    }
}

/// 告警呼吸通道（1.2s 正弦平滑；开启 `reduced_motion` 后保持静态 1.0，零闪烁）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AlertPulse {
    active: bool,
    phase: f32,
}

impl AlertPulse {
    /// 开关告警呼吸状态。
    pub fn set_active(&mut self, active: bool) {
        if !active {
            self.phase = 0.0;
        }
        self.active = active;
    }

    /// 当前是否处于活跃呼吸态。
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// 在非减弱动态效果下，活跃告警需要持续刷新。
    pub const fn is_settling(&self, reduced_motion: bool) -> bool {
        self.active && !reduced_motion
    }

    /// 推进呼吸相位，返回视觉透明度是否变化。
    pub fn step(&mut self, dt: f32, reduced_motion: bool) -> bool {
        if !self.active || reduced_motion {
            self.phase = 0.0;
            return false;
        }
        let dt = clamp_dt(dt);
        if dt <= 0.0 {
            return false;
        }
        self.phase = (self.phase + dt / ALERT_PERIOD).rem_euclid(1.0);
        true
    }

    /// 返回当前告警透明度因子（`0.45..=1.0`；非活跃或 `reduced_motion` 返回 `1.0`）。
    pub fn alpha(&self, reduced_motion: bool) -> f32 {
        if !self.active || reduced_motion {
            return 1.0;
        }
        let wave = 0.5 - 0.5 * (self.phase * std::f32::consts::TAU).cos();
        0.45 + 0.55 * wave
    }
}

/// 界面级轻量动效通道集合（悬停、按压、面板入场与数值阻尼）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimChannel {
    /// 悬停高亮权重（90ms）。
    pub hover: Tween,
    /// 按压反馈权重（60ms）。
    pub press: Tween,
    /// 面板淡入进度（140ms，`0.0..=1.0`）。
    pub panel: Tween,
    /// 数值/进度条平滑追随（180ms）。
    pub value: Tween,
    /// 告警呼吸通道（1.2s 周期）。
    pub alert: AlertPulse,
}

impl Default for AnimChannel {
    fn default() -> Self {
        Self {
            hover: Tween::new(0.0, HOVER_DURATION),
            press: Tween::new(0.0, PRESS_DURATION),
            panel: Tween::new(1.0, PANEL_DURATION),
            value: Tween::new(0.0, VALUE_DURATION),
            alert: AlertPulse::default(),
        }
    }
}

impl AnimChannel {
    /// 推进全部子通道，返回是否产生了视觉变化。
    pub fn tick(&mut self, dt: f32, reduced_motion: bool) -> bool {
        let a = self.hover.step(dt, reduced_motion);
        let b = self.press.step(dt, reduced_motion);
        let c = self.panel.step(dt, reduced_motion);
        let d = self.value.step(dt, reduced_motion);
        let e = self.alert.step(dt, reduced_motion);
        a || b || c || d || e
    }

    /// 是否仍有任意视觉通道尚未归位；返回 `false` 时下游 `PaintCache` 可恢复零重建。
    pub fn is_settling(&self, reduced_motion: bool) -> bool {
        self.hover.is_settling()
            || self.press.is_settling()
            || self.panel.is_settling()
            || self.value.is_settling()
            || self.alert.is_settling(reduced_motion)
    }

    /// 当前面板入场微位移（逻辑像素，`0.0..=PANEL_SLIDE_OFFSET`）。
    pub fn panel_offset_y(&self, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return 0.0;
        }
        (1.0 - self.panel.value().clamp(0.0, 1.0)) * PANEL_SLIDE_OFFSET
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::UiEvent;

    #[test]
    fn tick_advances_tween_and_clears_settling_when_converged() {
        let mut ch = AnimChannel::default();
        ch.hover.set_target(1.0);
        ch.panel.snap(0.0);
        ch.panel.set_target(1.0);
        assert!(ch.is_settling(false));
        assert!(ch.panel_offset_y(false) > 3.5);

        let ev = UiEvent::Tick { dt: 0.016 };
        let UiEvent::Tick { dt } = ev else {
            unreachable!()
        };
        assert!(ch.tick(dt, false));
        assert!(ch.hover.value() > 0.0 && ch.hover.value() < 1.0);

        // 连续推进足够帧后应彻底归位并停止脏标记。
        for _ in 0..40 {
            ch.tick(0.016, false);
        }
        assert!(!ch.is_settling(false));
        assert_eq!(ch.hover.value(), 1.0);
        assert_eq!(ch.panel.value(), 1.0);
        assert!(!ch.tick(0.016, false));
    }

    #[test]
    fn reduced_motion_snaps_immediately_and_disables_alert_flicker() {
        let mut ch = AnimChannel::default();
        ch.value.set_target(0.75);
        ch.panel.snap(0.0);
        ch.panel.set_target(1.0);
        ch.alert.set_active(true);

        assert!(ch.tick(0.016, true));
        assert_eq!(ch.value.value(), 0.75);
        assert_eq!(ch.panel.value(), 1.0);
        assert_eq!(ch.panel_offset_y(true), 0.0);
        assert_eq!(ch.alert.alpha(true), 1.0);
        assert!(!ch.is_settling(true));
        // 后续帧不再产生重绘脏标记。
        assert!(!ch.tick(0.016, true));
    }

    #[test]
    fn abnormal_dt_is_clamped_safely() {
        assert_eq!(clamp_dt(-1.0), 0.0);
        assert_eq!(clamp_dt(f32::NAN), 0.0);
        assert_eq!(clamp_dt(f32::INFINITY), 0.0);
        assert_eq!(clamp_dt(5.0), 0.1);
    }
}
