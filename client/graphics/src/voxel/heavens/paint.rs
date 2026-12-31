//! 画天空全景的两套管线和它们读的大气表。
use super::{Heavens, PANORAMA, SHADER};
use crate::voxel::VoxelRenderer;
use glam::Vec3;
use mw_scene::voxel::atmosphere::physical::PhysicalAir;
use mw_scene::voxel::atmosphere::{Atmosphere, CLEAR_SIZE, SPREAD_SIZE};
use mw_scene::voxel::daylight::AirModel;
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::*;

pub(in crate::voxel) const PHYSICAL_SHADER: &str = concat!(
    include_str!("../shaders/top/daylight.wgsl"),
    include_str!("../shaders/top/panorama_physical.wgsl")
);

pub(super) struct Painter {
    pub(super) pipeline: RenderPipeline,
    pub(super) group: BindGroup,
}

pub(super) fn tuned(device: &Device, queue: &Queue, block: &Buffer, air: &Atmosphere) -> Painter {
    let tables = [
        table(device, queue, "air clear", CLEAR_SIZE, &air.clear),
        table(device, queue, "air spread", [SPREAD_SIZE; 2], &air.spread),
    ];
    painter(device, "sky panorama", SHADER, block, &tables)
}

fn physical(device: &Device, queue: &Queue, block: &Buffer, air: &PhysicalAir) -> Painter {
    let spread = [SPREAD_SIZE; 2];
    let tables = [
        table(device, queue, "air molecules", CLEAR_SIZE, &air.molecules),
        table(device, queue, "air dust", CLEAR_SIZE, &air.dust),
        table(device, queue, "air spread thin", spread, &air.spread[0]),
        table(device, queue, "air spread thick", spread, &air.spread[1]),
    ];
    let label = "sky panorama physical";
    painter(device, label, PHYSICAL_SHADER, block, &tables)
}

fn table(
    device: &Device,
    queue: &Queue,
    label: &str,
    [w, h]: [usize; 2],
    data: &[Vec3],
) -> TextureView {
    let texels: Vec<[f32; 4]> = data.iter().map(|c| c.extend(1.).to_array()).collect();
    let descriptor = TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba32Float,
        usage: TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    let bytes = bytemuck::cast_slice(&texels);
    device
        .create_texture_with_data(queue, &descriptor, TextureDataOrder::LayerMajor, bytes)
        .create_view(&Default::default())
}

/// 第 0 项是天光数据块，之后依次是 `tables`。
fn painter(
    device: &Device,
    label: &str,
    source: &str,
    block: &Buffer,
    tables: &[TextureView],
) -> Painter {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some(label),
        source: ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(label),
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(PANORAMA.into())],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    });
    let mut entries = vec![BindGroupEntry {
        binding: 0,
        resource: block.as_entire_binding(),
    }];
    entries.extend(
        tables
            .iter()
            .zip(1..)
            .map(|(view, binding)| BindGroupEntry {
                binding,
                resource: BindingResource::TextureView(view),
            }),
    );
    let group = device.create_bind_group(&BindGroupDescriptor {
        label: Some(label),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    Painter { pipeline, group }
}

impl Heavens {
    /// 选了物理大气才烘它的表、编它的管线。建不成时沿用原来那套。
    pub(super) fn warm_physical(&mut self, device: &Device, queue: &Queue) {
        if self.wanted != AirModel::Physical || self.physical.is_some() {
            return;
        }
        let air = {
            mw_trace::zone!("load.atmosphere");
            PhysicalAir::shared()
        };
        mw_trace::zone!("load.panorama");
        match crate::guarded(device, || physical(device, queue, &self.block, air)) {
            Ok(painter) => self.physical = Some(painter),
            Err(e) => eprintln!("物理大气不可用，已跳过：{e}"),
        }
    }
}

impl VoxelRenderer {
    /// 最高档的天空和主光用哪套空气；其他档位不受影响。
    pub fn set_air_model(&mut self, device: &Device, model: AirModel) {
        if self.heavens.wanted != model {
            self.heavens.wanted = model;
            self.warm_effects(device);
        }
    }

    /// 最高档画不画分层的新云；其他档位不受影响。
    pub fn set_layered_sky(&mut self, on: bool) {
        self.heavens.layered_sky = on;
    }
}

#[cfg(test)]
mod tests;
