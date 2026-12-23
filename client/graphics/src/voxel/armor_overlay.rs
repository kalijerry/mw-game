//! 载具各向异性装甲受损叠加层（WGPU 后端）：零贴图程序化条带、接缝、裂隙、凹陷与焦痕通道。
//!
//! 几何与 LOD 裁剪由 [`mw_scene::scene::armor_overlay`] 提供；本模块不改动
//! `ChunkVertex` 20 字节布局及 6 位 `flags`。空列表时提前返回，零绑定与绘制开销。

mod parts;

pub use self::parts::ArmorOverlayGpuVertex;
use self::parts::Parts;
#[cfg(test)]
pub(super) use self::parts::SOURCE;
use super::VoxelRenderer;
use crate::origin::Origin;
use crate::pipeline::Output;
use mw_scene::scene::armor_overlay::ArmorOverlayList;
use wgpu::*;

/// 将 GPU 无关的 [`ArmorOverlayList`] 打包为减去渲染原点后的显卡顶点切片。
#[must_use]
pub fn pack_vertices(list: &ArmorOverlayList, origin: Origin) -> Vec<ArmorOverlayGpuVertex> {
    list.vertices
        .iter()
        .map(|v| ArmorOverlayGpuVertex {
            pos: origin.local(v.pos.into()).to_array(),
            normal: v.normal,
            uv: v.uv,
            params: v.params,
            light: v.light,
        })
        .collect()
}

#[derive(Default)]
pub(super) struct ArmorOverlay {
    vertices: Vec<ArmorOverlayGpuVertex>,
    indices: Vec<u32>,
    parts: Option<Parts>,
}

impl VoxelRenderer {
    /// 设置当前帧要绘制的载具装甲受损叠加层；传 `None` 或空列表时立即清空并跳过绘制。
    pub fn set_armor_overlay(&mut self, list: Option<&ArmorOverlayList>) {
        self.armor_overlay.vertices.clear();
        self.armor_overlay.indices.clear();
        let Some(ov) = list.filter(|ov| !ov.is_empty()) else {
            return;
        };
        self.armor_overlay
            .vertices
            .extend(pack_vertices(ov, self.origin));
        self.armor_overlay.indices.extend_from_slice(&ov.indices);
    }

    /// 返回当前帧待绘制的装甲叠加层索引数量（空列表时为 `0`）。
    #[must_use]
    pub fn armor_overlay_index_count(&self) -> usize {
        self.armor_overlay.indices.len()
    }

    /// 备好装甲叠加层管线与顶点缓冲；空列表时直接早退，零 GPU 资源分配或写入。
    pub(crate) fn prepare_armor_overlay(&mut self, device: &Device, output: Output) {
        if self.armor_overlay.indices.is_empty() {
            return;
        }
        let parts = self
            .armor_overlay
            .parts
            .get_or_insert_with(|| Parts::new(device, &self.globals));
        parts.write_mesh(
            device,
            &self.queue,
            &self.armor_overlay.vertices,
            &self.armor_overlay.indices,
        );
        if parts
            .pipeline
            .as_ref()
            .is_none_or(|(was, _)| *was != output)
        {
            parts.pipeline = Some((output, parts.build(device, output)));
        }
    }

    /// 绘制方块破坏裂纹、破口与载具装甲受损叠加层（空列表各自早退）。
    pub(super) fn draw_surface_overlays(&self, pass: &mut RenderPass<'_>) {
        self.draw_crack(pass);
        self.draw_breach(pass);
        self.draw_armor_overlay(pass);
    }

    /// 绘制装甲叠加层；空列表时立即早退，不产生任何管线绑定或绘制调用。
    pub(super) fn draw_armor_overlay(&self, pass: &mut RenderPass<'_>) {
        let count = self.armor_overlay.indices.len() as u32;
        if count == 0 {
            return;
        }
        if let Some((parts, (_, pipeline), vb, ib)) =
            self.armor_overlay.parts.as_ref().and_then(|p| {
                Some((
                    p,
                    p.pipeline.as_ref()?,
                    p.vertex_buf.as_ref()?,
                    p.index_buf.as_ref()?,
                ))
            })
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &parts.group, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use mw_scene::scene::armor_overlay::{ArmorOverlayEntry, ArmorOverlayLod, SEAM_NEG_V};

    #[test]
    fn gpu_vertex_layout_is_56_bytes_and_packs_origin_offset() {
        assert_eq!(std::mem::size_of::<ArmorOverlayGpuVertex>(), 56);
        let far = Origin::default()
            .follow(DVec3::new(8192.0, 10.0, -4096.0))
            .expect("origin should shift");
        let entry = ArmorOverlayEntry {
            cell: [8193, 10, -4095],
            face: 2,
            damage: 0.6,
            dent: 0.3,
            scorch: 0.2,
            seam_mask: SEAM_NEG_V,
            light: [0.25, 0.75],
            ..Default::default()
        };
        let list = ArmorOverlayList::build(
            &[entry],
            DVec3::new(8193.0, 12.0, -4095.0),
            &ArmorOverlayLod::default(),
        );
        let packed = pack_vertices(&list, far);
        assert_eq!(packed.len(), 4);
        assert!(packed[0].pos[0].abs() < 4.0);
        assert!(packed[0].pos[2].abs() < 4.0);
        assert_eq!(packed[0].light, [0.25, 0.75]);
    }

    #[test]
    fn armor_overlay_shader_passes_naga_validation() {
        let res = crate::shader_check::validate(SOURCE);
        assert!(res.is_ok(), "armor_overlay.wgsl failed validation: {res:?}");
    }
}
