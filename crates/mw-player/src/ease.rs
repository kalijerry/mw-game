//! 上台阶时的镜头缓冲。身体一步抬上去，镜头分几步跟上，避免画面猛地一跳。
//!
//! 只影响画面相机；瞄准、碰撞和联机重走仍用身体的真实位置。

/// 镜头还落在身体下面多少格。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StepEase {
    before: f32,
    now: f32,
}

impl StepEase {
    /// 推进一个物理步：先按 `speed`（格每秒）追上，再记下这一步抬了多高。
    pub(crate) fn step(&mut self, rise: f32, most: f32, speed: f32, dt: f32) {
        self.before = self.now;
        self.now = (self.now - speed * dt).max(0.0);
        if rise > 0.0 {
            self.now = (self.now + rise).min(most);
        }
    }

    /// 两个物理步之间的落差，`alpha` 同身体位置的插值系数。
    pub(crate) fn drop_at(&self, alpha: f32) -> f32 {
        self.before + (self.now - self.before) * alpha
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_caught_up_gradually_and_never_jumps() {
        let mut ease = StepEase::default();
        ease.step(0.5, 0.6, 6.0, 1.0 / 120.0);
        assert_eq!(ease.drop_at(0.0), 0.0);
        assert_eq!(ease.drop_at(1.0), 0.5);
        for _ in 0..20 {
            ease.step(0.0, 0.6, 6.0, 1.0 / 120.0);
        }
        assert_eq!(ease.drop_at(1.0), 0.0);
    }
}
