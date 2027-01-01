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
        let source = install(
            &source,
            include_str!("shaders/top/lamp_visibility.wgsl"),
            self.cube.is_some(),
        )
        .ok_or("灯光查询入口与内置着色器不匹配")?;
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

// 前面按行拼接的着色器统一用 LF，检出时的模板也可能用 CRLF。
// 只有一个明确的替换点才安装变体，避免静默编译回原来的体素入口。
pub(super) fn install(source: &str, template: &str, cache: bool) -> Option<String> {
    let template = template.replace("\r\n", "\n");
    let (before, after) = source.split_once(&template)?;
    if after.contains(&template) {
        return None;
    }
    if cache {
        let cached = concat!(
            include_str!("../ray_lamps/cube_mapping.wgsl"),
            include_str!("ray_lamps/cache.wgsl")
        );
        Some(format!("{before}{cached}{after}"))
    } else {
        let inline = include_str!("ray_lamps/visibility.wgsl");
        Some(format!("enable wgpu_ray_query;\n{before}{inline}{after}"))
    }
}

#[cfg(test)]
mod tests {
    use super::install;

    #[test]
    fn installs_only_at_a_unique_entry_with_either_checkout_line_ending() {
        let lf = include_str!("shaders/top/lamp_visibility.wgsl").replace("\r\n", "\n");
        for template in [lf.clone(), lf.replace('\n', "\r\n")] {
            let source = format!("// start\n{lf}// end\n");
            for cache in [false, true] {
                let result = install(&source, &template, cache).unwrap();
                assert_eq!(result.matches("fn lamp_visibility(").count(), 1);
                assert_eq!(result.contains("rayQueryInitialize("), !cache);
                assert_eq!(result.contains("textureLoad(lamp_cells,"), cache);
                assert!(result.contains("// start\n") && result.ends_with("// end\n"));
                assert!(install("", &template, cache).is_none());
                assert!(install(&source.repeat(2), &template, cache).is_none());
            }
        }
    }
}
