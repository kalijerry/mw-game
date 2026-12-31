//! 灯影逐个画投影子的机器部件。
use super::{PartRun, Parts, Pick};
use crate::voxel::lamp_maps::cluster::digest;
use crate::voxel::lamp_maps::movers::{overlaps, Caster, Source};
use glam::Vec3;
use mw_scene::voxel::MeshPart;
use wgpu::*;

/// 形状坐标里的包围盒。
pub(super) fn bounds(mesh: &MeshPart) -> [Vec3; 2] {
    let start = [Vec3::INFINITY, Vec3::NEG_INFINITY];
    mesh.vertices.iter().fold(start, |[low, high], v| {
        let p = Vec3::from(v.pos);
        [low.min(p), high.max(p)]
    })
}

impl Parts {
    pub(in crate::voxel) fn lamp_casters(&self, within: [Vec3; 2], out: &mut Vec<Caster>) {
        let Some(stock) = self.stock.as_ref() else {
            return;
        };
        let casting = |run: &PartRun| {
            let shape = run.shape;
            Pick::Casting.of(run).map(move |i| (shape, i))
        };
        for (shape, instance) in self.runs.iter().flat_map(casting) {
            let drawn = stock
                .shapes
                .get(shape as usize)
                .is_some_and(|s| s.count > 0);
            let Some((one, [low, high])) = self
                .local
                .get(instance as usize)
                .filter(|_| drawn)
                .zip(stock.boxes.get(shape as usize))
            else {
                continue;
            };
            let (middle, half) = ((*low + *high) * 0.5, (*high - *low) * 0.5);
            let rows = one.rows.map(|r| r.map(|v| v as f32));
            let row = |k: usize| Vec3::new(rows[k][0], rows[k][1], rows[k][2]);
            let at = Vec3::from_array(std::array::from_fn(|k| row(k).dot(middle) + rows[k][3]));
            let reach = Vec3::from_array(std::array::from_fn(|k| row(k).abs().dot(half)));
            if !overlaps(within, at - reach, at + reach) {
                continue;
            }
            out.push(Caster {
                source: Source::Part { shape, instance },
                low: at - reach,
                high: at + reach,
                // 受光变化不改影子。
                hash: digest(u64::from(shape), &one.to_bytes()[..48]),
            });
        }
    }

    /// 管线和绑定组由调用方设好。
    pub(in crate::voxel) fn draw_one(&self, pass: &mut RenderPass<'_>, shape: u32, instance: u32) {
        let Some(stock) = self.stock.as_ref() else {
            return;
        };
        let Some(s) = stock.shapes.get(shape as usize) else {
            return;
        };
        pass.set_vertex_buffer(0, stock.vertices.slice(..));
        pass.set_vertex_buffer(1, self.poses[self.ring.current()].buffer().slice(..));
        pass.set_index_buffer(stock.indices.slice(..), IndexFormat::Uint32);
        pass.draw_indexed(s.first..s.first + s.count, s.base, instance..instance + 1);
    }
}
