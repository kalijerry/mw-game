//! 灯影逐只画生物：每只单独一项投射体。
use super::Creatures;
use crate::voxel::lamp_maps::cluster::digest;
use crate::voxel::lamp_maps::movers::{overlaps, Caster, Source};
use glam::{DVec3, Vec3};
use mw_scene::voxel::creature::herd::CreatureInstance;
use wgpu::*;

impl Creatures {
    pub(in crate::voxel) fn lamp_casters(
        &self,
        origin: [i64; 2],
        within: [Vec3; 2],
        out: &mut Vec<Caster>,
    ) {
        let Some(stock) = self.stock.as_ref() else {
            return;
        };
        let shift = DVec3::new(origin[0] as f64, 0., origin[1] as f64);
        for run in &self.runs {
            let Some(span) = stock.spans.get(run.shape as usize) else {
                continue;
            };
            for instance in run.first..run.first + run.count {
                let Some(one) = self.now.get(instance as usize) else {
                    continue;
                };
                let feet = (DVec3::from(one.feet) - shift).as_vec3();
                let reach = Vec3::splat(radius(span.reach, span.lifts, one));
                if !overlaps(within, feet - reach, feet + reach) {
                    continue;
                }
                out.push(Caster {
                    source: Source::Creature {
                        shape: run.shape,
                        instance,
                    },
                    low: feet - reach,
                    high: feet + reach,
                    hash: digest(u64::from(run.shape), &one.to_bytes(origin)),
                });
            }
        }
    }

    /// 管线和绑定组由调用方设好。
    pub(in crate::voxel) fn draw_one(&self, pass: &mut RenderPass<'_>, shape: u32, instance: u32) {
        let Some(stock) = self.stock.as_ref() else {
            return;
        };
        let Some(s) = stock.spans.get(shape as usize) else {
            return;
        };
        pass.set_vertex_buffer(0, stock.vertices.slice(..));
        pass.set_vertex_buffer(1, stock.joints.slice(..));
        pass.set_vertex_buffer(2, self.slots[self.ring.current()].now.buffer().slice(..));
        pass.set_index_buffer(stock.indices.slice(..), IndexFormat::Uint32);
        pass.draw_indexed(s.first..s.first + s.count, s.base, instance..instance + 1);
    }
}

/// 绕脚底的包围半径。关节只绕转轴转，所以 `reach` 之外只多出升降量。
fn radius(reach: f32, lifts: u16, one: &CreatureInstance) -> f32 {
    let lift = one
        .joints
        .iter()
        .enumerate()
        .filter(|(k, _)| lifts & (1 << k) != 0)
        .fold(0f32, |most, (_, v)| most.max(v.abs()));
    (reach + lift) * one.scale
}
