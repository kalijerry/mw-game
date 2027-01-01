//! 近灯和主视图贡献大的灯各有六面小阴影图。灯和周围区块都没变时沿用旧图。
//! 着色器在 `shaders/top/lamps.wgsl`。
use super::batch::{record_plan, BatchPlan};
use super::effects::Effects;
use super::facing::Facing;
use super::select::{self, NearFar};
use super::stained::Stained;
use super::{lighting, VoxelRenderer};
use crate::gpu_timer::GpuTimer;
use crate::view::View;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use pick::{Entry, Roster};
use wgpu::*;

pub(super) use bindings::Layout;
use movers::MoverMaps;

mod bindings;
mod bins;
mod build;
mod casters;
pub(super) mod cluster;
mod cube;
mod mode;
pub(super) mod movers;
mod pick;
pub(super) mod shapes;
pub(super) use pick::tint;

/// 同时有影子的灯数。与 `EDGE` 都和着色器里的同名常量一致。
const LAMPS: usize = 8;
/// 没有图、沿体素网格查遮挡的灯最多几盏，也要和着色器一致。
const MORE: usize = 56;
const EDGE: u32 = 256;
/// 动态偏移要求的对齐。
const STRIDE: u64 = 256;
const HEADER: u64 = std::mem::size_of::<Block>() as u64;
// 只在原有布局末尾追加控制字，保留导入包对静态灯、移动灯与分箱的偏移。
const CONTROL: u64 = HEADER + std::mem::size_of::<lighting::Table>() as u64;
const BYTES: u64 = CONTROL + 16;
const _: () = assert!(BYTES <= 16 * 1024);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    faces: [[f32; 16]; 6],
    lamps: [Entry; LAMPS],
    more: [Entry; MORE],
    local: [f32; 4], // 移动灯分区的最小角和灯数，0 盏时不读后面的表
    static_lamps: bins::Table,
}

impl Block {
    fn upload(&self, queue: &Queue, buffer: &Buffer) {
        mw_trace::zone!("draw.scene.static-lamps.upload", HEADER);
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(self));
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Face {
    view_proj: [f32; 16],
    at: [f32; 4],
    pad: [f32; 44],
}

pub(super) struct LampMaps {
    layers: Vec<TextureView>,
    movers: MoverMaps,
    faces: Buffer,
    face_group: BindGroup,
    pub(super) lamps: Buffer,
    pub(super) whole: TextureView,
    pub group: BindGroup,
    pub beams: Option<lighting::BeamBounds>,
    pub ray_heights: Option<[f32; 2]>,
    pub ray_lights: crate::ray_lamps::cube_cache::Lights,
    /// 和灯影绑在同一组。
    pub stained: Stained,
    roster: Roster,
    order: NearFar,
    plan: BatchPlan,
    scratch: select::Scratch,
    control: [f32; 4],
}

impl LampMaps {
    /// 灯的位置换了记法（渲染原点挪了），图全部重画。
    pub fn forget(&mut self) {
        self.roster = Roster::default();
    }
}

impl VoxelRenderer {
    /// 选灯并重画变了的灯影。在 `prepare` 之后、打光之前调用。
    pub(crate) fn draw_lamps(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        eye: Vec3,
        view: &View,
        (lamp_rays, movers_on): (bool, bool),
        timer: Option<&GpuTimer>,
    ) {
        let tier = self.tier();
        let style = self.active_lamp_style();
        let wanted = self.effects.has(Effects::LAMP) && self.effects.has(Effects::SHADOW);
        let ray_enabled = lamp_rays && self.active().light_rays.is_some();
        if movers_on {
            self.dynamic.split_clusters();
            self.unseen.split_clusters();
        }
        let inputs = movers::inputs(
            &self.dynamic,
            &self.unseen,
            &self.creatures,
            &self.parts,
            self.origin.blocks(),
        );
        let Some(maps) = self.shadow.as_mut().and_then(|s| s.lamps.as_mut()) else {
            return;
        };
        let Some(pipeline) = &self.pipelines.lamp_shadow else {
            return;
        };
        let control = style.map_or([0.; 4], super::LampStyle::control);
        if control != maps.control {
            maps.control = control;
            self.queue
                .write_buffer(&maps.lamps, CONTROL, bytemuck::bytes_of(&control));
        }
        let turned = cube::projections();
        let mut block = Block {
            faces: turned.map(|m| m.to_cols_array()),
            more: [Entry::zeroed(); MORE],
            lamps: [Entry::zeroed(); LAMPS],
            local: [0.; 4],
            static_lamps: bins::Table::zeroed(),
        };
        maps.beams = None;
        maps.ray_heights = None;
        maps.ray_lights = Default::default();
        if self.effects.has(Effects::LAMP) {
            if let Some((area, mut table)) = lighting::gather(
                self.origin,
                eye,
                [
                    self.local_lights.as_slice(),
                    &self.held_lights,
                    &self.moving_lights,
                    if style.is_some() {
                        &self.spark_lights
                    } else {
                        &[]
                    },
                ],
                &mut self.spaces,
            ) {
                block.local = area;
                if ray_enabled {
                    maps.ray_heights = table.long_ray_heights();
                    if crate::ray_lamps::cube_mode() {
                        maps.ray_lights = table.ray_lights();
                    }
                }
                if self.effects.has(Effects::SHAFTS) {
                    maps.beams = table.prepare_beams(
                        tier,
                        eye,
                        Mat4::from_cols_array(&self.globals_now.eye_proj),
                        self.particles.smoke(),
                    );
                }
                self.queue
                    .write_buffer(&maps.lamps, HEADER, bytemuck::bytes_of(&table));
            }
        }
        if !wanted {
            maps.movers.updated = 0;
            bins::record(&block.static_lamps, 0);
            block.upload(&self.queue, &maps.lamps);
            return;
        }
        // 沿用主视图不抖动的旋转和投影，末列换成相对视点的深度偏移。
        let screen = mode::enabled(tier, lamp_rays).then(|| {
            Mat4::from_cols(
                view.steady.x_axis,
                view.steady.y_axis,
                view.steady.z_axis,
                view.eye_proj.w_axis,
            )
        });
        let jobs = maps
            .roster
            .choose_with_view(&self.chunks, eye, &turned, screen);
        {
            mw_trace::zone!("draw.scene.lamps.record");
            // 本帧画完就有静止图的灯，才能往上叠会动的东西。
            let lamps: [_; LAMPS] = std::array::from_fn(|slot| {
                let held = maps.roster.held[slot].as_ref()?;
                let ready = held.drawn || jobs.iter().any(|job| job.0 == slot);
                ready.then(|| (Vec3::from(held.lamp.at), f32::from(held.lamp.level) + 1.))
            });
            maps.movers.plan(
                (device, encoder),
                maps.whole.texture(),
                &lamps,
                &turned,
                Some(&inputs).filter(|_| movers_on),
            );
            let mut redrawn = 0u64;
            for (slot, mask) in jobs {
                let held = maps.roster.held[slot].as_mut().unwrap();
                let at = Vec3::from(held.lamp.at);
                let first = slot * 6;
                let start = STRIDE * first as u64;
                if !held.drawn {
                    let faces = turned.map(|m| Face {
                        view_proj: m.to_cols_array(),
                        at: at.extend(0.).into(),
                        pad: [0.; 44],
                    });
                    self.queue
                        .write_buffer(&maps.faces, start, bytemuck::cast_slice(&faces));
                }
                for k in (0..6).filter(|&k| mask & (1 << k) != 0) {
                    let casters = held.casters.visible(k);
                    maps.order.sort(&self.chunks, at, casters);
                    select::plan_opaque(
                        &self.chunks,
                        &maps.order,
                        Facing::Eye(at),
                        &mut maps.scratch,
                        &mut maps.plan,
                    );
                    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                        label: Some("lamp shadow"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                            view: (maps.movers.still_layer(first + k))
                                .unwrap_or(&maps.layers[first + k]),
                            depth_ops: Some(Operations {
                                load: LoadOp::Clear(1.),
                                store: StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        ..Default::default()
                    });
                    pass.set_pipeline(pipeline);
                    for (i, group) in self.groups.iter().enumerate() {
                        pass.set_bind_group(i as u32, group, &[]);
                    }
                    let offset = (start + STRIDE * k as u64) as u32;
                    pass.set_bind_group(3, &maps.face_group, &[offset]);
                    record_plan(&mut pass, &self.arena, &maps.plan, None);
                    redrawn |= 1 << (first + k);
                }
                held.recorded();
            }
            let draw = movers::Draw {
                inputs: &inputs,
                pipelines: &self.pipelines,
                groups: &self.groups,
                zero_origin: &self.dynamic_origin_group,
                face: &maps.face_group,
                stride: STRIDE,
            };
            maps.movers
                .composite(encoder, &maps.layers, redrawn, Some(&draw));
            if mw_trace::recording() {
                static MOVED: mw_trace::Site =
                    mw_trace::Site::new("lamp shadow faces with movers", file!(), line!());
                mw_trace::plot(&MOVED, f64::from(maps.movers.updated));
            }
        }
        block.lamps = maps.roster.entries();
        maps.roster.rest(&mut block.more);
        let active = bins::active(&block.more);
        if ray_enabled {
            let heights = block.more[..active]
                .iter()
                .filter(|lamp| lamp.at[3] >= 11.)
                .map(|lamp| lamp.at[1]);
            maps.ray_heights = crate::ray_lamps::height_range(
                maps.ray_heights.into_iter().flatten().chain(heights),
            );
        }
        block.static_lamps = bins::Table::build(eye, &block.more[..active]);
        bins::record(&block.static_lamps, active);
        block.upload(&self.queue, &maps.lamps);
        if let Some(t) = timer {
            t.mark(encoder, "lamps");
        }
    }
}
