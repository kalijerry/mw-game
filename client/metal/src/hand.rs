//! 原生 Metal 第一人称手部与手持物品渲染通道及手持光源状态。
//!
//! 手部独立绘制在最终输出目标（`BGRA8Unorm`）上、超分与解析之后、`egui` 界面之前，
//! 自带每帧清零的 `Depth32Float` 深度缓冲，保证手持模型永不穿墙且不被超分拖影。

#[cfg(target_os = "macos")]
mod gpu;
#[cfg(target_os = "macos")]
mod setup;

use bytemuck::{Pod, Zeroable};
use glam::Mat3;

use crate::Renderer;

/// [`HandVertex::image`] 最高位置位时按火苗面片着色（`normal` 存放底色 RGB）。
pub const FLAME_IMAGE: u32 = 1 << 31;

/// 第一人称手部固定垂直视野（度），避免疾跑 FOV 变化拉长手臂。
pub const HAND_FOV: f32 = 68.0;

/// 跨后端无关的手部贴图数据（`RGBA8` 字节流）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandImage {
    /// 贴图宽度（像素）。
    pub width: u32,
    /// 贴图高度（像素）。
    pub height: u32,
    /// 紧密排列的 `width * height * 4` RGBA 字节。
    pub pixels: Vec<u8>,
}

/// 视图空间（`+X` 右，`+Y` 上，`-Z` 前）里的第一人称手部顶点（36 字节）。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct HandVertex {
    /// 视图空间位置。
    pub pos: [f32; 3],
    /// 视图空间法线（火苗面片时为底色 RGB）。
    pub normal: [f32; 3],
    /// 贴图坐标。
    pub uv: [f32; 2],
    /// 贴图数组层索引，或带 [`FLAME_IMAGE`] 标记。
    pub image: u32,
}

/// 手部所在位置光照强度（`0.0..=1.0`）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HandLight {
    /// 天空光分量。
    pub sky: f32,
    /// 方块光分量（含手持发光物自身亮度）。
    pub block: f32,
    /// 太阳直照通达系数。
    pub sun: f32,
}

/// 单帧第一人称手部绘制输入。
pub struct HandDraw<'a> {
    /// 每 3 个顶点构成一个三角形。
    pub vertices: &'a [HandVertex],
    /// 贴图缓存键；不变时跳过纹理数组重传。
    pub key: u64,
    /// 本帧手部与手持模型引用的贴图列表。
    pub images: &'a [HandImage],
    /// 视图空间到世界空间的旋转矩阵。
    pub view_to_world: Mat3,
    /// 手部所在处的光照信息。
    pub light: HandLight,
}

/// 最近邻将任意尺寸 `HandImage` 缩放到目标正方形边长 `side`。
#[must_use]
#[cfg(any(target_os = "macos", test))]
pub(crate) fn resize_nearest_rgba(img: &HandImage, side: u32) -> Vec<u8> {
    let side = side.max(1);
    let mut out = vec![0u8; (side * side * 4) as usize];
    let expected = (img.width as usize)
        .saturating_mul(img.height as usize)
        .saturating_mul(4);
    if img.width == 0 || img.height == 0 || img.pixels.len() != expected {
        return out;
    }
    for y in 0..side {
        let sy = (u64::from(y) * u64::from(img.height) / u64::from(side)) as usize;
        for x in 0..side {
            let sx = (u64::from(x) * u64::from(img.width) / u64::from(side)) as usize;
            let src = (sy * img.width as usize + sx) * 4;
            let dst = (y as usize * side as usize + x as usize) * 4;
            out[dst..dst + 4].copy_from_slice(&img.pixels[src..src + 4]);
        }
    }
    out
}

impl Renderer {
    /// 更新本帧第一人称手部与手持模型；传 `None` 或空网格时隐藏。
    pub fn set_hand(&mut self, draw: Option<HandDraw<'_>>) {
        self.inner.set_hand(draw);
    }

    /// 更新手持光源世界坐标（64 位浮点）与发光强度（`0.0` 关闭）。
    pub fn set_hand_lamp(&mut self, pos: [f64; 3], emission: f32) {
        self.inner.set_hand_lamp(pos, emission);
    }

    /// 返回当前手持光源 `[x, y, z, emission]`。
    pub fn hand_lamp(&self) -> [f64; 4] {
        self.inner.hand_lamp()
    }

    /// 当前是否挂有待绘制的第一人称手部网格。
    pub fn has_hand(&self) -> bool {
        self.inner.has_hand()
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::HandPass;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_vertex_is_36_bytes_and_nearest_resize_preserves_pixels() {
        assert_eq!(std::mem::size_of::<HandVertex>(), 36);
        let img = HandImage {
            width: 2,
            height: 2,
            pixels: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
            ],
        };
        let out = resize_nearest_rgba(&img, 4);
        assert_eq!(out.len(), 64);
        assert_eq!(&out[0..4], &[255, 0, 0, 255]);
        assert_eq!(&out[12..16], &[0, 255, 0, 255]);
        assert_eq!(&out[60..64], &[255, 255, 0, 255]);
    }
}
