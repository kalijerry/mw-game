//! 镜头各步能拿到的输入。
use super::LensSettings;
use crate::caps::{Channel, Channels};
use crate::effect::FrameInputs;
use glam::{Mat4, Vec3};
use wgpu::{CommandEncoder, Device, Queue, TextureView};

/// 录命令要用的东西。
pub struct LensGpu<'a> {
    /// 设备。
    pub device: &'a Device,
    /// 队列。
    pub queue: &'a Queue,
    /// 这一帧的编码器。
    pub encoder: &'a mut CommandEncoder,
}

/// 太阳或月亮在画面上的样子。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkySource {
    /// 在画面的哪里，左上角是 0、右下角是 1。画面外的会超出这个范围，背对着为 `None`。
    pub at: Option<[f32; 2]>,
    /// 半径，占画面高度的几成。
    pub radius: f32,
    /// 线性亮度，已经算上天气。被云或雨遮住时变暗。
    pub color: [f32; 3],
}

impl SkySource {
    /// 把天上的一个方向投到画面上。`eye_proj` 见 [`FrameInputs::eye_proj`]。
    pub fn project(eye_proj: Mat4, toward: Vec3) -> Option<[f32; 2]> {
        let p = eye_proj * toward.extend(0.);
        (p.w > 1e-4).then(|| [0.5 + 0.5 * p.x / p.w, 0.5 - 0.5 * p.y / p.w])
    }
}

/// 一帧镜头的输入。没有的就是 `None`，不要拿别的东西冒充。
#[derive(Clone)]
pub struct LensInputs<'a> {
    /// 相机和尺寸。
    pub frame: FrameInputs,
    /// 这一帧隔了多少毫秒。
    pub delta_ms: f32,
    /// 镜头设置。
    pub settings: LensSettings,
    /// 场景的线性颜色，单采样，没有界面，也没叠过光斑。
    pub color: Option<&'a TextureView>,
    /// 单采样的场景深度，近处为 0。
    pub depth: Option<&'a TextureView>,
    /// 1×1 的曝光倍率。
    pub exposure: Option<&'a TextureView>,
    /// 太阳和月亮，依次。
    pub sky: [SkySource; 2],
    /// 日月各露出几成，2×1，依次是太阳、月亮。[`super::Slot::Visibility`] 填。
    pub visibility: Option<TextureView>,
    /// 场景里的亮点，线性颜色。[`super::Slot::Highlights`] 填。
    pub highlights: Option<TextureView>,
}

impl LensInputs<'_> {
    /// 手上有哪些通道，按实际给的贴图算。
    pub fn channels(&self) -> Channels {
        let mut have = Channels::NONE;
        if self.color.is_some() {
            have = have.with(Channel::LinearColor);
        }
        if self.depth.is_some() {
            have = have.with(Channel::Depth);
        }
        have
    }
}
