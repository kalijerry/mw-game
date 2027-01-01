//! 局部灯影只读已上传的网格和灯表，火花取自当前帧粒子。
use crate::voxel::{pack::Tier, VoxelRenderer};

mod sparks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LampStyle {
    pub enabled: Option<bool>,
    pub shapes: bool,
    pub saturation: u8,
    pub receivers: bool,
    pub mask: bool,
    pub flicker: u8,
    pub sparks: u8,
}

impl Default for LampStyle {
    fn default() -> Self {
        Self {
            enabled: None,
            shapes: true,
            saturation: 100,
            receivers: true,
            mask: true,
            flicker: 40,
            sparks: 4,
        }
    }
}

impl LampStyle {
    fn active(self, tier: Tier, builtin: bool) -> bool {
        builtin
            && matches!(tier, Tier::Top | Tier::Cinema)
            && self.enabled.unwrap_or_else(|| tier.detailed_lamps())
    }

    pub(in crate::voxel) fn control(self) -> [f32; 4] {
        let flags = 8
            | u8::from(self.shapes)
            | (u8::from(self.mask) << 1)
            | (u8::from(self.receivers) << 2);
        [
            f32::from(flags),
            f32::from(self.saturation.min(200)) / 100.,
            f32::from(self.flicker.min(100)) / 100.,
            0.,
        ]
    }
}

impl VoxelRenderer {
    /// 只更新参数，不重建灯影图。关闭时不得继续照亮上一帧的粒子。
    pub fn set_lamp_style(&mut self, style: LampStyle) {
        if style != self.lamp_style {
            self.lamp_style = style;
            self.spark_lights.clear();
        }
    }

    pub fn active_lamp_style(&self) -> Option<LampStyle> {
        self.lamp_style
            .active(self.tier(), self.pack.is_builtin())
            .then_some(self.lamp_style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_only_builtin_cinema_and_clamps_uploads() {
        let auto = LampStyle::default();
        for tier in [
            Tier::Baseline,
            Tier::Low,
            Tier::Medium,
            Tier::High,
            Tier::Top,
            Tier::Cinema,
        ] {
            assert_eq!(auto.active(tier, true), tier == Tier::Cinema);
            assert!(!auto.active(tier, false));
        }
        let on = LampStyle {
            enabled: Some(true),
            saturation: 255,
            flicker: 255,
            ..auto
        };
        assert!(on.active(Tier::Top, true));
        assert!(!on.active(Tier::High, true));
        assert_eq!(on.control(), [15., 2., 1., 0.]);
    }
}
