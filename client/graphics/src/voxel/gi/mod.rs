//! 体素漫反射的采样偏好。屏幕接触遮蔽独立于探针通道和镜面反射。
use super::{pack::Tier, VoxelRenderer};

/// 屏幕空间的接触遮蔽。数值写入帧常量，零保留给原有画质。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum Occlusion {
    /// 只保留顶点自带的遮蔽。
    Off = -1,
    /// 六个深度点估计局部遮挡。
    Screen = 1,
    /// 沿切面两侧搜索地平线并积分。
    #[default]
    Horizon = 2,
}

/// 探针通道的细节，通道开关与总射线预算由间接光画质项决定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampling {
    /// 每个采样点分配 1 到 8 个方向。
    pub samples: u8,
    /// 全分辨率，关闭时宽高各半。
    pub full: bool,
    /// 命中点接收上次探针的漫反射。
    pub multi: bool,
    /// 漫反射色彩比例，百分数。
    pub bleed: u8,
    /// 联合空间邻域和上帧受光做去噪。
    pub denoise: bool,
}

impl Default for Sampling {
    fn default() -> Self {
        Self {
            samples: 2,
            full: false,
            multi: true,
            bleed: 100,
            denoise: true,
        }
    }
}

/// 内置分层画法的增强参数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// 未指定时仅影视启用。
    pub enabled: Option<bool>,
    /// 与探针通道分开的接触遮蔽。
    pub occlusion: Occlusion,
    /// 仅间接光通道启用时生效。
    pub sampling: Sampling,
}

impl VoxelRenderer {
    /// 只记录偏好。切换接触遮蔽不必重建探针和管线。
    pub fn set_gi_settings(&mut self, settings: Settings) {
        self.gi = settings;
    }

    /// 反馈给装配入口。无增强时沿用各档原来的探针参数。
    pub fn gi_sampling(&self) -> Option<Sampling> {
        (self.layered()
            && self.pack.is_builtin()
            && self.gi.enabled.unwrap_or(self.tier() == Tier::Cinema))
        .then_some(self.gi.sampling)
    }

    pub(super) fn contact_mode(&self) -> i32 {
        if self.gi_sampling().is_some() {
            self.gi.occlusion as i32
        } else {
            0
        }
    }
}
