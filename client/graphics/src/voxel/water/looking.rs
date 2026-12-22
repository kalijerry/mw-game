//! 一张平面倒影的资源和画法：翻过去的相机先写几何贴图，再打光。选高度和摆相机在 `planar.rs`。
use super::planar::{above, Seen, LAP};
use crate::pipeline::{Output, DEPTH};
use crate::targets;
use crate::view::{Lens, Rays};
use crate::voxel::deferred::Geometry;
use crate::voxel::gpu_buf::GrowBuffer;
use crate::voxel::select::{Change, Selection};
use crate::voxel::{batch, indirect_buffer, Globals, VoxelRenderer};
use glam::Vec2;
use wgpu::*;

/// 照着一个高度画的倒影。
pub(super) struct Looking {
    globals: Buffer,
    lens: Buffer,
    group: BindGroup,
    selection: Selection,
    indirect: Option<GrowBuffer>,
    geometry: Geometry,
    pub color: TextureView,
    pub depth: TextureView,
}

/// 着色器只读、每帧重写的小缓冲。
pub(super) fn uniform(device: &Device, label: &str, size: usize) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn target(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        depth_slice: None,
        view,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(Color::TRANSPARENT),
            store: StoreOp::Store,
        },
    })
}

impl Looking {
    pub fn new(v: &VoxelRenderer, device: &Device, format: TextureFormat, size: [u32; 2]) -> Self {
        let made = |label, format| {
            let output = Output { format, samples: 1 };
            targets::texture(device, label, size, output, TextureUsages::TEXTURE_BINDING)
        };
        let depth = made("planar depth", DEPTH);
        let globals = uniform(device, "planar globals", std::mem::size_of::<Globals>());
        let lens = uniform(device, "planar lens", std::mem::size_of::<Rays>());
        let mut entries = vec![
            BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: lens.as_entire_binding(),
            },
        ];
        entries.extend(v.heavens.entries());
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("planar globals"),
            layout: &v.layouts.globals,
            entries: &entries,
        });
        Self {
            globals,
            lens,
            group,
            selection: Selection::default(),
            indirect: (v.indirect.is_some())
                .then(|| indirect_buffer(device, "planar indirect", 1024)),
            geometry: Geometry::new(device, &v.layouts, size, &depth),
            color: made("planar", format).create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
        }
    }

    pub fn size(&self) -> [u32; 2] {
        let texture = self.color.texture();
        [texture.width(), texture.height()]
    }

    /// 摆好相机，选出要画的区块。返回水面着色要用的镜头。
    pub fn aim(&mut self, v: &VoxelRenderer, device: &Device, lens: &Lens, height: f32) -> Seen {
        let view_proj = lens.view_proj();
        let rays = lens.rays(Vec2::ZERO);
        let globals = Globals {
            view_proj: view_proj.to_cols_array(),
            inv_view_proj: view_proj.inverse().to_cols_array(),
            eye_time: lens.eye.extend(v.globals_now.eye_time[3]).to_array(),
            ..v.globals_now
        };
        // 切掉水下部分要用的三个数放在镜头参数空着的位置。
        let mut cut = rays;
        let size = self.size();
        cut.corner[3] = height - LAP;
        cut.right[3] = 1. / size[0] as f32;
        cut.down[3] = 1. / size[1] as f32;
        let write = |buffer, bytes| v.queue.write_buffer(buffer, 0, bytes);
        write(&self.globals, bytemuck::bytes_of(&globals));
        write(&self.lens, bytemuck::bytes_of(&cut));
        let area = above(view_proj, height);
        let change = self.selection.update(&v.chunks, area, lens.eye, |_| {});
        if let Some(args) = self.indirect.as_mut().filter(|_| change == Change::Rebuilt) {
            let cmds = bytemuck::cast_slice(&self.selection.opaque.cmds);
            args.write_bytes(device, &v.queue, cmds);
        }
        Seen::new(view_proj, rays, lens.eye, height)
    }

    /// `solid` 写几何，`light` 打光。
    pub fn paint(
        &self,
        v: &VoxelRenderer,
        encoder: &mut CommandEncoder,
        [solid, light]: [&RenderPipeline; 2],
        shadow: &BindGroup,
    ) {
        let depth = |ops| {
            Some(RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: ops,
                stencil_ops: None,
            })
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("planar solid"),
            color_attachments: &self.geometry.layers.each_ref().map(target),
            depth_stencil_attachment: depth(Some(Operations {
                load: LoadOp::Clear(1.),
                store: StoreOp::Store,
            })),
            ..Default::default()
        });
        v.bind(&mut pass, solid);
        pass.set_bind_group(0, &self.group, &[]);
        let args = self.indirect.as_ref().map(|b| b.buffer());
        batch::record_plan(&mut pass, &v.arena, &self.selection.opaque, args);
        if v.dynamic.has_draw() {
            pass.set_bind_group(2, &v.dynamic_origin_group, &[]);
            v.dynamic.draw(&mut pass);
        }
        drop(pass);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("planar light"),
            color_attachments: &[target(&self.color)],
            depth_stencil_attachment: depth(None),
            ..Default::default()
        });
        pass.set_pipeline(light);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_bind_group(1, &self.geometry.group, &[]);
        pass.set_bind_group(3, shadow, &[]);
        pass.draw(0..3, 0..1);
    }
}
