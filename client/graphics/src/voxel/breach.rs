//! 洁净室漏风处高亮叠加层：把资源包的 `cleanroom_breach_highlight` 贴图画在缺口方格六面上。
//! 着色器在 `shaders/breach.wgsl`；与裂纹叠加层分开保存，互不覆盖。
mod parts;

use super::VoxelRenderer;
use crate::pipeline::Output;
use parts::{Parts, Vertex};
use wgpu::*;

#[cfg(test)]
pub(super) const SOURCE: &str = parts::SOURCE;

/// 略微抬出格面，避免与相邻实体方块深度竞争。
const OFFSET: f64 = 0.004;

/// 六个面：四个角（按 `0..1` 局域坐标）和对应外法线、UV。
const QUADS: [[[f64; 3]; 4]; 6] = [
    [[1., 0., 1.], [1., 0., 0.], [1., 1., 0.], [1., 1., 1.]],
    [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]],
    [[0., 1., 1.], [1., 1., 1.], [1., 1., 0.], [0., 1., 0.]],
    [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
    [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]],
    [[1., 0., 0.], [0., 0., 0.], [0., 1., 0.], [1., 1., 0.]],
];
const NORMALS: [[f64; 3]; 6] = [
    [1., 0., 0.],
    [-1., 0., 0.],
    [0., 1., 0.],
    [0., -1., 0.],
    [0., 0., 1.],
    [0., 0., -1.],
];
const UVS: [[f32; 2]; 4] = [[0., 1.], [1., 1.], [1., 0.], [0., 0.]];

#[derive(Default)]
pub(super) struct Breach {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    parts: Option<Parts>,
    has_texture: bool,
}

fn append_cell(
    origin: crate::origin::Origin,
    cell: [i64; 3],
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
) {
    for (quad, n) in QUADS.iter().zip(NORMALS) {
        let base = vertices.len() as u32;
        for (corner, uv) in quad.iter().copied().zip(UVS) {
            let world = [
                cell[0] as f64 + corner[0] + n[0] * OFFSET,
                cell[1] as f64 + corner[1] + n[1] * OFFSET,
                cell[2] as f64 + corner[2] + n[2] * OFFSET,
            ];
            vertices.push(Vertex {
                pos: origin.local(world.into()).to_array(),
                uv,
            });
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

impl VoxelRenderer {
    /// 上传洁净室漏风处高亮贴图（`Rgba8Unorm`，正方形非空）。
    pub fn set_breach_texture(
        &mut self,
        device: &Device,
        queue: &Queue,
        size: u32,
        pixels: &[u8],
    ) -> Result<(), String> {
        let want = (size as usize)
            .saturating_mul(size as usize)
            .saturating_mul(4);
        if size == 0 || pixels.len() != want {
            return Err("漏风高亮贴图须为非空正方形 RGBA 图像".into());
        }
        match &mut self.breach.parts {
            Some(parts) => parts.set_texture(device, queue, &self.globals, size, pixels),
            None => {
                self.breach.parts = Some(Parts::new(device, queue, &self.globals, size, pixels));
            }
        }
        self.breach.has_texture = true;
        Ok(())
    }

    /// 是否已上传漏风高亮贴图。
    pub fn has_breach_texture(&self) -> bool {
        self.breach.has_texture
    }

    /// 设置这一帧要高亮的漏风方格坐标；传空切片清除。
    pub fn set_breach(&mut self, cells: &[[i64; 3]]) {
        self.breach.vertices.clear();
        self.breach.indices.clear();
        if !self.breach.has_texture || cells.is_empty() {
            return;
        }
        for &cell in cells {
            append_cell(
                self.origin,
                cell,
                &mut self.breach.vertices,
                &mut self.breach.indices,
            );
        }
    }

    /// 备好这一帧的漏风高亮管线与缓冲。
    pub(crate) fn prepare_breach(&mut self, device: &Device, output: Output) {
        if self.breach.indices.is_empty() {
            return;
        }
        let Some(parts) = self.breach.parts.as_mut() else {
            return;
        };
        parts.write_mesh(
            device,
            &self.queue,
            &self.breach.vertices,
            &self.breach.indices,
        );
        if parts
            .pipeline
            .as_ref()
            .is_none_or(|(was, _)| *was != output)
        {
            parts.pipeline = Some((output, parts.build(device, output)));
        }
    }

    /// 绘制漏风高亮叠加层（前向与延迟管线共用，不写深度）。
    pub(super) fn draw_breach(&self, pass: &mut RenderPass<'_>) {
        let count = self.breach.indices.len() as u32;
        let parts = self.breach.parts.as_ref().filter(|_| count > 0);
        if let Some((parts, (_, pipeline), vb, ib)) = parts.and_then(|p| {
            Some((
                p,
                p.pipeline.as_ref()?,
                p.vertex_buf.as_ref()?,
                p.index_buf.as_ref()?,
            ))
        }) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &parts.group, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
    }
}

impl crate::Renderer {
    /// 把资源包加载的漏风处高亮贴图交给体素渲染器。
    pub fn set_breach_texture(&mut self, size: u32, pixels: &[u8]) -> Result<(), String> {
        let Some(voxel) = self.voxel.as_mut() else {
            return Err("体素渲染器尚未开启".into());
        };
        voxel.set_breach_texture(&self.screen.device, &self.screen.queue, size, pixels)
    }

    /// 体素渲染器是否已载入漏风高亮贴图。
    pub fn has_breach_texture(&self) -> bool {
        self.voxel
            .as_ref()
            .is_some_and(VoxelRenderer::has_breach_texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breach_cell_builds_six_faces_relative_to_origin() {
        let origin = crate::origin::Origin::default()
            .follow(glam::DVec3::new(8192.0, 0.0, -8192.0))
            .unwrap();
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        append_cell(origin, [8194, 12, -8190], &mut vertices, &mut indices);
        assert_eq!((vertices.len(), indices.len()), (24, 36));
        assert!(vertices
            .iter()
            .all(|v| { v.pos[0] > 1.9 && v.pos[0] < 3.1 && v.pos[1] > 11.9 && v.pos[2] > 1.9 }));
    }
}
