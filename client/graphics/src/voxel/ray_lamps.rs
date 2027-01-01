//! 主画面不透明打光的硬件遮挡变体。
use super::{clear, deferred, pack::ShaderPack};
use crate::pipeline::Output;
use crate::ray_lamps::cube_cache;
use wgpu::*;

#[derive(Clone)]
pub(super) struct Layout {
    pub group: BindGroupLayout,
    pub cube: Option<cube_cache::Layout>,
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
                        visibility: ShaderStages::FRAGMENT | ShaderStages::COMPUTE,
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
            let cube =
                crate::ray_lamps::cube_mode().then(|| cube_cache::Layout::new(device, &group));
            let bindings = cube.as_ref().map_or(&group, |layout| &layout.sample);
            let [g, geometry, lamps, shadow] = existing.map(Some);
            let pipeline = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("ray lighting pipeline layout"),
                bind_group_layouts: &[g, geometry, lamps, shadow, Some(bindings)],
                immediate_size: 0,
            });
            Self {
                group,
                pipeline,
                cube,
            }
        }) {
            Ok(layout) => Some(layout),
            Err(error) => {
                eprintln!("硬件灯光布局不可用，沿用体素步进（{error}）");
                None
            }
        }
    }

    pub fn pipeline(
        &self,
        device: &Device,
        pack: &ShaderPack,
        output: Output,
    ) -> Result<RenderPipeline, String> {
        let source = clear::pipelines::source(device, &pack.source, false);
        // 仅主画面的打光管线换遮挡入口。其他通道仍编译原来的 WGSL。
        let needle = include_str!("shaders/top/lamp_visibility.wgsl").replace("\r\n", "\n");
        if !source.contains(&needle) {
            return Err("灯光查询入口与内置着色器不匹配".into());
        }
        let source = if self.cube.is_some() {
            let cached = concat!(
                include_str!("../ray_lamps/cube_mapping.wgsl"),
                include_str!("ray_lamps/cache.wgsl")
            );
            source.replace(&needle, cached)
        } else {
            let inline = source.replace(&needle, include_str!("ray_lamps/visibility.wgsl"));
            if !inline.contains("rayQueryInitialize(&query, lamp_boxes,") {
                return Err("缺少内联硬件灯光查询".into());
            }
            format!("enable wgpu_ray_query;\n{inline}")
        };
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("hardware lamp visibility"),
            source: ShaderSource::Wgsl(source.into()),
        });
        Ok(deferred::light_pipeline(
            device,
            &module,
            &self.pipeline,
            output,
        ))
    }
}
