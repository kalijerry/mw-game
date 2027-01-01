//! 主画面不透明打光的硬件遮挡变体。
use super::{clear, deferred, pack::ShaderPack};
use crate::pipeline::Output;
use wgpu::*;

#[derive(Clone)]
pub(super) struct Layout {
    pub group: BindGroupLayout,
    pipeline: PipelineLayout,
}

impl Layout {
    pub fn new(device: &Device, existing: [&BindGroupLayout; 4]) -> Option<Self> {
        if !crate::ray_lamps::enabled(device) {
            return None;
        }
        match crate::guarded(device, || {
            let group = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("ray lighting layout"),
                entries: &[
                    BindGroupLayoutEntry {
                        binding: 0,
                        visibility: ShaderStages::FRAGMENT,
                        ty: BindingType::AccelerationStructure {
                            vertex_return: false,
                        },
                        count: None,
                    },
                    BindGroupLayoutEntry {
                        binding: 1,
                        visibility: ShaderStages::FRAGMENT,
                        ty: BindingType::Buffer {
                            ty: BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
            let [g, geometry, lamps, shadow] = existing.map(Some);
            let pipeline = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("ray lighting pipeline layout"),
                bind_group_layouts: &[g, geometry, lamps, shadow, Some(&group)],
                immediate_size: 0,
            });
            Self { group, pipeline }
        }) {
            Ok(layout) => Some(layout),
            Err(error) => {
                eprintln!("硬件灯光布局不可用，沿用体素步进（{error}）");
                None
            }
        }
    }

    pub fn pipeline(&self, device: &Device, pack: &ShaderPack, output: Output) -> RenderPipeline {
        let source = clear::pipelines::source(device, &pack.source, false);
        // 仅主画面的打光管线换遮挡入口。其他通道仍编译原来的 WGSL。
        let source = source
            .replace(
                "let met = walk_grid_visibility(eye_to + side,",
                "let met = lamp_ray_visibility(false, eye_to + side,",
            )
            .replace(
                "let hit = walk_grid_visibility(start, aim /",
                "let hit = lamp_ray_visibility(true, start, aim /",
            );
        let source = format!(
            "enable wgpu_ray_query;\n{source}\n{}",
            include_str!("ray_lamps/visibility.wgsl")
        );
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("hardware lamp visibility"),
            source: ShaderSource::Wgsl(source.into()),
        });
        deferred::light_pipeline(device, &module, &self.pipeline, output)
    }
}
