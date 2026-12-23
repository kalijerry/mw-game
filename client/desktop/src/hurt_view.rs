//! 玩家受击时的画面与镜头反馈：红色暗角脉冲强度、相机滚转与轻微后仰。
//!
//! 只管理纯表现计时器与视角扰动，不修改模拟状态、瞄准射线或网络协议。

use glam::Vec3;

/// 单次受击反馈的总持续时长（秒）。
pub(crate) const HURT_DURATION: f32 = 0.32;
/// 脉冲快速攀升到峰值所占的归一化时长比例（约 35 ms）。
const ATTACK_FRAC: f32 = 0.11;
/// 触发瞬间立即呈现的起步比例，避免受击首帧无画面反应。
const INITIAL_LEVEL: f32 = 0.5;
/// 满强度受击时的最大镜头滚转角（弧度，约 6.3°）。
const MAX_ROLL_RAD: f32 = 0.11;
/// 满强度受击时的最大轻微抬头后仰角（弧度，约 2.0°）。
const MAX_PITCH_RAD: f32 = 0.035;
/// 来源方向在相机右轴上的水平投影阈值；低于该值视为正前/正后或无方向。
const SIDE_DEADZONE: f32 = 0.15;

/// 一局游戏内的玩家受击反馈状态。
#[derive(Debug)]
pub(crate) struct HurtView {
    /// 剩余反馈时长（秒）。
    timer: f32,
    /// 本次脉冲总时长（秒）。
    duration: f32,
    /// 本次受击强度（`0.0..=1.0`），按扣血量缩放。
    intensity: f32,
    /// 镜头滚转方向（`+1.0` 向右倾，`-1.0` 向左倾）。
    roll_sign: f32,
    /// 无明确侧向来源时交替使用的方向符号，避免连续受击朝同一侧生硬抖动。
    alt_sign: f32,
    /// 最近一次受击方向相对视角正前方的水平方位角（弧度，`0` 正前，正值向右）。
    hit_bearing: Option<f32>,
}

impl Default for HurtView {
    fn default() -> Self {
        Self {
            timer: 0.0,
            duration: HURT_DURATION,
            intensity: 0.0,
            roll_sign: 1.0,
            alt_sign: 1.0,
            hit_bearing: None,
        }
    }
}

impl HurtView {
    /// 触发或刷新一次受击反馈。
    ///
    /// - `at`: 玩家当前位置（世界坐标）。
    /// - `amount`: 本次扣除的生命点数，用于缩放脉冲与倾斜幅度。
    /// - `from`: 可选伤害来源坐标；有侧向分量时镜头向远离受击侧的方向偏转。
    /// - `forward` / `up`: 玩家当前视角朝向与上方。
    pub(crate) fn trigger(
        &mut self,
        at: [f64; 3],
        amount: u32,
        from: Option<[f64; 3]>,
        forward: Vec3,
        up: Vec3,
    ) {
        let scale = 0.55 + 0.45 * (amount as f32 / 6.0).clamp(0.0, 1.0);
        // 连续受击时不让较轻的后续命中把当前未消退的画面强度骤降。
        self.intensity = scale.max(self.flash());
        self.duration = HURT_DURATION;
        self.timer = HURT_DURATION;
        let right = forward.cross(up).normalize_or_zero();
        let fwd_h = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
        let right_h = Vec3::new(right.x, 0.0, right.z).normalize_or_zero();
        self.hit_bearing = from.and_then(|src| {
            let horiz = Vec3::new((src[0] - at[0]) as f32, 0.0, (src[2] - at[2]) as f32)
                .normalize_or_zero();
            if horiz.length_squared() < 1e-6 || fwd_h.length_squared() < 1e-6 {
                return None;
            }
            Some(horiz.dot(right_h).atan2(horiz.dot(fwd_h)))
        });
        let dir_sign = from.and_then(|src| {
            let horiz = Vec3::new((src[0] - at[0]) as f32, 0.0, (src[2] - at[2]) as f32)
                .normalize_or_zero();
            if horiz.length_squared() < 1e-6 || right.length_squared() < 1e-6 {
                return None;
            }
            let dot = horiz.dot(right);
            (dot.abs() >= SIDE_DEADZONE).then(|| -dot.signum())
        });
        self.roll_sign = match dir_sign {
            Some(sign) => sign,
            None => {
                let sign = self.alt_sign;
                self.alt_sign = -self.alt_sign;
                sign
            }
        };
    }

    /// 推进受击计时器 `dt` 秒；忽略非有限或非正步长。
    pub(crate) fn step(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || self.timer <= 0.0 {
            return;
        }
        self.timer = (self.timer - dt).max(0.0);
        if self.timer == 0.0 {
            self.intensity = 0.0;
            self.hit_bearing = None;
        }
    }

    /// 清空当前受击脉冲（用于死亡、重生或切回菜单）。
    pub(crate) fn reset(&mut self) {
        self.timer = 0.0;
        self.intensity = 0.0;
        self.hit_bearing = None;
    }

    /// 当前受击方向弧 `(方位角弧度, 强度)`，未激活或无来源方向时返回 `None`。
    pub(crate) fn hit_arc(&self) -> Option<(f32, f32)> {
        let strength = self.flash();
        (strength > 0.01).then_some((self.hit_bearing?, strength))
    }

    /// 当前是否仍在受击反馈动画内。
    pub(crate) fn active(&self) -> bool {
        self.timer > 0.0
    }

    /// 当前红色暗角与镜头扰动强度（`0.0..=1.0`）：快速攀升至峰值，再平滑衰减归零。
    pub(crate) fn flash(&self) -> f32 {
        if self.timer <= 0.0 || self.duration <= 0.0 {
            return 0.0;
        }
        let u = (1.0 - self.timer / self.duration).clamp(0.0, 1.0);
        let env = if u < ATTACK_FRAC {
            INITIAL_LEVEL + (1.0 - INITIAL_LEVEL) * (u / ATTACK_FRAC)
        } else {
            let tail = ((1.0 - u) / (1.0 - ATTACK_FRAC)).clamp(0.0, 1.0);
            tail * tail
        };
        (self.intensity * env).clamp(0.0, 1.0)
    }

    /// 将受击滚转与轻微后仰叠加到相机朝向与上方；关闭震动或未激活时原样返回。
    pub(crate) fn apply_view(&self, allow_shake: bool, forward: Vec3, up: Vec3) -> (Vec3, Vec3) {
        if !allow_shake || !self.active() {
            return (forward, up);
        }
        let f = forward.normalize_or_zero();
        let right = f.cross(up).normalize_or_zero();
        if f.length_squared() < 1e-6 || right.length_squared() < 1e-6 {
            return (forward, up);
        }
        let ortho_up = right.cross(f).normalize_or(up);
        let strength = self.flash();
        let pitch = strength * MAX_PITCH_RAD;
        let roll = self.roll_sign * strength * MAX_ROLL_RAD;
        let (sp, cp) = pitch.sin_cos();
        let pitched_f = (f * cp + ortho_up * sp).normalize_or(f);
        let pitched_up = (ortho_up * cp - f * sp).normalize_or(ortho_up);
        let (sr, cr) = roll.sin_cos();
        let rolled_up = (pitched_up * cr + right * sr).normalize_or(pitched_up);
        let clean_right = pitched_f.cross(rolled_up).normalize_or(right);
        let clean_up = clean_right.cross(pitched_f).normalize_or(rolled_up);
        (pitched_f, clean_up)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_peaks_quickly_and_decays_to_zero() {
        let mut h = HurtView::default();
        assert!(!h.active());
        assert_eq!(h.flash(), 0.0);

        h.trigger([0.0, 0.0, 0.0], 6, None, Vec3::NEG_Z, Vec3::Y);
        assert!(h.active());
        let start = h.flash();
        assert!(start > 0.4 && start < 0.6, "触发首帧应立即显现: {start}");

        h.step(HURT_DURATION * ATTACK_FRAC);
        let peak = h.flash();
        assert!(peak > 0.99, "约 35 ms 处应达满峰值: {peak}");

        h.step(0.14);
        let mid = h.flash();
        assert!(mid > 0.0 && mid < peak, "衰减中段应平滑下降: {mid}");

        // 忽略非法步长
        h.step(-1.0);
        h.step(f32::NAN);
        assert!((h.flash() - mid).abs() < 1e-6);

        h.step(HURT_DURATION);
        assert!(!h.active());
        assert_eq!(h.flash(), 0.0);
    }

    #[test]
    fn intensity_scales_with_damage_amount() {
        let (mut light, mut heavy) = (HurtView::default(), HurtView::default());
        light.trigger([0.0; 3], 1, None, Vec3::NEG_Z, Vec3::Y);
        heavy.trigger([0.0; 3], 6, None, Vec3::NEG_Z, Vec3::Y);
        light.step(HURT_DURATION * ATTACK_FRAC);
        heavy.step(HURT_DURATION * ATTACK_FRAC);
        assert!(
            heavy.flash() > light.flash() + 0.3,
            "重伤峰值应明显高于轻伤: heavy={} light={}",
            heavy.flash(),
            light.flash()
        );
    }

    #[test]
    fn directional_hit_rolls_away_from_attacker_side() {
        // 面朝 -Z 时，相机右轴为 +X。
        let (mut from_right, mut from_left) = (HurtView::default(), HurtView::default());
        from_right.trigger([0.0; 3], 4, Some([3.0, 0.0, 0.0]), Vec3::NEG_Z, Vec3::Y);
        from_left.trigger([0.0; 3], 4, Some([-3.0, 0.0, 0.0]), Vec3::NEG_Z, Vec3::Y);
        from_right.step(HURT_DURATION * ATTACK_FRAC);
        from_left.step(HURT_DURATION * ATTACK_FRAC);

        let (_, up_r) = from_right.apply_view(true, Vec3::NEG_Z, Vec3::Y);
        let (_, up_l) = from_left.apply_view(true, Vec3::NEG_Z, Vec3::Y);
        assert!(up_r.x < -0.05, "右侧受击应向左偏转: {up_r:?}");
        assert!(up_l.x > 0.05, "左侧受击应向右偏转: {up_l:?}");
    }

    #[test]
    fn neutral_hits_alternate_roll_direction() {
        let mut h = HurtView::default();
        h.trigger([0.0; 3], 2, None, Vec3::NEG_Z, Vec3::Y);
        let (_, up1) = h.apply_view(true, Vec3::NEG_Z, Vec3::Y);
        h.trigger([0.0; 3], 2, None, Vec3::NEG_Z, Vec3::Y);
        let (_, up2) = h.apply_view(true, Vec3::NEG_Z, Vec3::Y);
        assert!(
            up1.x * up2.x < 0.0,
            "无方向受击应左右交替倾斜: {up1:?} vs {up2:?}"
        );
    }

    #[test]
    fn disabled_shake_and_reset_keep_view_orthonormal_and_clean() {
        let mut h = HurtView::default();
        h.trigger([0.0; 3], 6, Some([2.0, 0.0, -1.0]), Vec3::NEG_Z, Vec3::Y);
        h.step(HURT_DURATION * ATTACK_FRAC);

        assert_eq!(
            h.apply_view(false, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y),
            "关闭震动时视角不得改动"
        );

        let (f, u) = h.apply_view(true, Vec3::NEG_Z, Vec3::Y);
        assert!((f.length() - 1.0).abs() < 1e-5);
        assert!((u.length() - 1.0).abs() < 1e-5);
        assert!(
            f.dot(u).abs() < 1e-5,
            "输出基向量必须正交: dot={}",
            f.dot(u)
        );
        assert!(f.y > 0.01, "受击应带轻微抬头后仰: {f:?}");

        h.reset();
        assert!(!h.active());
        assert_eq!(h.flash(), 0.0);
        assert_eq!(
            h.apply_view(true, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y)
        );
    }
}
