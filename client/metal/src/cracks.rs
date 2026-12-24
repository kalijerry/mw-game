//! 原生 Metal 挖掘裂纹（本机与远端）与厂房洁净室漏风高亮叠加层通道。
//!
//! 几何数据在 CPU 侧保留 64 位精度，编码绘制时才减去当前 [`RenderOrigin`] 转换为 `f32`，
//! 因此在任意远坐标或原点切换之间均保持对齐不抖动。

#[cfg(target_os = "macos")]
mod breach;
#[cfg(target_os = "macos")]
mod fallback;
#[cfg(target_os = "macos")]
mod gpu;

#[cfg(any(target_os = "macos", test))]
use bytemuck::{Pod, Zeroable};
use mw_scene::scene::crack::CrackOverlay;
#[cfg(any(target_os = "macos", test))]
use mw_scene::scene::crack::CRACK_STAGES;

use crate::origin::Coord;
#[cfg(any(target_os = "macos", test))]
use crate::origin::RenderOrigin;
use crate::Renderer;

/// 裂纹顶点（32 字节）。
#[cfg(any(target_os = "macos", test))]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct CrackGpuVertex {
    pub(crate) pos: [f32; 3],
    pub(crate) uv: [f32; 2],
    pub(crate) light: [f32; 2],
    pub(crate) stage: u32,
}

/// 将 `CrackOverlay` 列表按 `origin` 压成单精度顶点与合并索引缓冲。
#[cfg(any(target_os = "macos", test))]
pub(crate) fn pack_cracks(
    overlays: &[CrackOverlay],
    origin: RenderOrigin,
) -> (Vec<CrackGpuVertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for ov in overlays {
        let base = verts.len() as u32;
        let stage = u32::from(ov.stage.min((CRACK_STAGES - 1) as u8));
        verts.extend(ov.vertices.iter().map(|v| CrackGpuVertex {
            pos: origin.local_vec3(glam::DVec3::from_array(v.pos)).to_array(),
            uv: v.uv,
            light: v.light,
            stage,
        }));
        indices.extend(ov.indices.iter().map(|&idx| base + idx));
    }
    (verts, indices)
}

impl Renderer {
    /// 上传 10 阶段方块挖掘裂纹贴图（同尺寸正方形 RGBA）；未调用时自动使用内置退路贴图。
    pub fn set_crack_textures(&mut self, size: u32, layers: &[Vec<u8>]) -> Result<(), String> {
        self.inner.set_crack_textures(size, layers)
    }

    /// 设置本帧待绘制的本机与远端挖掘裂纹叠加层；传空切片清空。
    pub fn set_cracks(&mut self, overlays: &[CrackOverlay]) {
        self.inner.set_cracks(overlays);
    }

    /// 上传厂房洁净室漏风高亮贴图（正方形 RGBA）。
    pub fn set_breach_texture(&mut self, size: u32, pixels: &[u8]) -> Result<(), String> {
        self.inner.set_breach_texture(size, pixels)
    }

    /// 是否已上传厂房漏风高亮贴图（为 `false` 时上层自动回退到橙色描边）。
    pub fn has_breach_texture(&self) -> bool {
        self.inner.has_breach_texture()
    }

    /// 更新厂房漏风高亮单元（64 位 [`Coord`]）；传空切片清空。
    pub fn set_breach(&mut self, cells: &[[Coord; 3]]) {
        self.inner.set_breach(cells);
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::CracksPass;

#[cfg(test)]
mod tests {
    use super::*;
    use mw_scene::scene::crack::crack_overlay;

    #[test]
    fn pack_cracks_subtracts_far_origin_precisely() {
        assert_eq!(std::mem::size_of::<CrackGpuVertex>(), 32);
        let far: Coord = 10_000_000_000;
        let origin = RenderOrigin::from_units([far.div_euclid(4096), (-far).div_euclid(4096)]);
        let [ox, oz] = origin.blocks();
        let ov = crack_overlay([far, 64, -far], 0.5, &[], None, [0.5, 1.0]).expect("overlay");
        let (verts, idx) = pack_cracks(&[ov], origin);
        assert_eq!((verts.len(), idx.len()), (24, 36));
        let expected_x = (far - ox) as f32;
        let expected_z = (-far - oz) as f32;
        assert!(verts
            .iter()
            .all(|v| (v.pos[0] - expected_x).abs() < 1.1 && (v.pos[2] - expected_z).abs() < 1.1));
    }
}
