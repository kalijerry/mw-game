//! 近灯和主视图贡献大的灯各有六面小阴影图。灯和周围区块都没变时沿用旧图。
//! 着色器在 `shaders/top/lamps.wgsl`。
use super::batch::{record_plan, BatchPlan};
use super::effects::Effects;
use super::facing::Facing;
use super::select::{self, NearFar};
use super::stained::Stained;
use super::{lighting, VoxelRenderer};
use crate::gpu_timer::GpuTimer;
use crate::pipeline::DEPTH;
use crate::view::View;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use pick::{Entry, Roster};
use wgpu::*;

use bindings::bind;
pub(super) use bindings::Layout;

mod bindings;
mod bins;
mod casters;
mod cube;
mod mode;
mod pick;
pub(super) use pick::tint;

/// 同时有影子的灯数。与 `EDGE` 都和着色器里的同名常量一致。
const LAMPS: usize = 8;
/// 没有图、沿体素网格查遮挡的灯最多几盏，也要和着色器一致。
const MORE: usize = 56;
const EDGE: u32 = 256;
/// 动态偏移要求的对齐。
const STRIDE: u64 = 256;
const HEADER: u64 = std::mem::size_of::<Block>() as u64;
const BYTES: u64 = HEADER + std::mem::size_of::<lighting::Table>() as u64;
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
    faces: Buffer,
    face_group: BindGroup,
    lamps: Buffer,
    whole: TextureView,
    pub group: BindGroup,
    pub beams: Option<lighting::BeamBounds>,
    /// 和灯影绑在同一组。
    pub stained: Stained,
    roster: Roster,
    order: NearFar,
    plan: BatchPlan,
    scratch: select::Scratch,
}

impl LampMaps {
    /// 染色图换新后重建绑定。
    pub fn rebind(&mut self, device: &Device, layout: &BindGroupLayout) {
        self.group = bind(
            device,
            layout,
            (&self.lamps, &self.whole, &self.stained.shown),
        );
    }

    /// 灯的位置换了记法（渲染原点挪了），图全部重画。
    pub fn forget(&mut self) {
        self.roster = Roster::default();
    }

    pub fn new(device: &Device, layout: &Layout) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("voxel lamp shadow maps"),
            size: Extent3d {
                width: EDGE,
                height: EDGE,
                depth_or_array_layers: LAMPS as u32 * 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = |base, count, dimension| {
            texture.create_view(&TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: base,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        let buffer = |label, size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let layers = LAMPS as u32 * 6;
        let faces = buffer("voxel lamp faces", STRIDE * u64::from(layers));
        let lamps = buffer("voxel lamps", BYTES);
        let face_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("lamp face"),
            layout: &layout.face,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &faces,
                    offset: 0,
                    size: BufferSize::new(STRIDE),
                }),
            }],
        });
        let whole = view(0, layers, TextureViewDimension::D2Array);
        let stained = Stained::new(device);
        let group = bind(device, &layout.maps, (&lamps, &whole, &stained.shown));
        Self {
            layers: (0..layers)
                .map(|k| view(k, 1, TextureViewDimension::D2))
                .collect(),
            faces,
            face_group,
            lamps,
            whole,
            group,
            beams: None,
            stained,
            roster: Roster::default(),
            order: NearFar::default(),
            plan: BatchPlan::default(),
            scratch: select::Scratch::default(),
        }
    }
}

impl VoxelRenderer {
    /// 选灯并重画变了的灯影。在 `prepare` 之后、打光之前调用。
    pub(crate) fn draw_lamps(
        &mut self,
        encoder: &mut CommandEncoder,
        eye: Vec3,
        view: &View,
        lamp_rays: bool,
        timer: Option<&GpuTimer>,
    ) {
        let tier = self.tier();
        let wanted = self.effects.has(Effects::LAMP) && self.effects.has(Effects::SHADOW);
        let Some(maps) = self.shadow.as_mut().and_then(|s| s.lamps.as_mut()) else {
            return;
        };
        let Some(pipeline) = &self.pipelines.lamp_shadow else {
            return;
        };
        let turned = cube::projections();
        let mut block = Block {
            faces: turned.map(|m| m.to_cols_array()),
            more: [Entry::zeroed(); MORE],
            lamps: [Entry::zeroed(); LAMPS],
            local: [0.; 4],
            static_lamps: bins::Table::zeroed(),
        };
        maps.beams = None;
        if self.effects.has(Effects::LAMP) {
            if let Some((area, mut table)) = lighting::gather(
                self.origin,
                eye,
                [&self.local_lights, &self.held_lights, &self.moving_lights],
                &mut self.spaces,
            ) {
                block.local = area;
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
                            view: &maps.layers[first + k],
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
                }
                held.recorded();
            }
        }
        block.lamps = maps.roster.entries();
        maps.roster.rest(&mut block.more);
        let active = bins::active(&block.more);
        block.static_lamps = bins::Table::build(eye, &block.more[..active]);
        bins::record(&block.static_lamps, active);
        block.upload(&self.queue, &maps.lamps);
        if let Some(t) = timer {
            t.mark(encoder, "lamps");
        }
    }
}
