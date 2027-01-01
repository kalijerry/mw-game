//! 各步的管线和绑定组。
use crate::buffers::Buffers;
use crate::screen::Screen;
use mw_graphics::{effect::GeometryInputs, grid::VoxelGrid};
use wgpu::*;

pub struct Pipelines {
    pub insert: ComputePipeline,
    pub trace: ComputePipeline,
    pub merge: [ComputePipeline; 3],
    pub irradiance: ComputePipeline,
    pub args: ComputePipeline,
    pub neighbors: [ComputePipeline; 2],
    resolve: ComputePipeline,
    filtered: ComputePipeline,
}

/// 一帧用的绑定组。
pub struct Groups {
    pub insert: BindGroup,
    pub trace: BindGroup,
    pub merge: [BindGroup; 3],
    pub irradiance: BindGroup,
    pub args: BindGroup,
    pub neighbors: [BindGroup; 2],
    pub resolve: BindGroup,
}

const COMMON: &str = include_str!("shaders/common.wgsl");
const SURFACE: &str = include_str!("shaders/surface.wgsl");
const MARCH: &str = include_str!("shaders/march.wgsl");
const LOOKUP: &str = include_str!("shaders/lookup.wgsl");

/// 各步拼好的着色器源码：登记、追踪、合并、最远级合并、受光、屏幕累积、派发大小、查邻居。
fn sources() -> [String; 8] {
    let join = |parts: &[&str]| parts.concat();
    [
        join(&[COMMON, SURFACE, include_str!("shaders/insert.wgsl")]),
        join(&[
            COMMON,
            SURFACE,
            mw_graphics::grid::LOD_SOURCE,
            MARCH,
            LOOKUP,
            include_str!("shaders/trace.wgsl"),
        ]),
        join(&[COMMON, include_str!("shaders/merge.wgsl")]),
        join(&[COMMON, include_str!("shaders/merge_far.wgsl")]),
        join(&[
            COMMON,
            mw_graphics::grid::LOD_SOURCE,
            MARCH,
            include_str!("shaders/irradiance.wgsl"),
        ]),
        join(&[
            COMMON,
            SURFACE,
            LOOKUP,
            include_str!("shaders/resolve.wgsl"),
            include_str!("shaders/gi_denoise.wgsl"),
        ]),
        join(&[COMMON, include_str!("shaders/args.wgsl")]),
        join(&[COMMON, LOOKUP, include_str!("shaders/neighbors.wgsl")]),
    ]
}

fn module(device: &Device, source: &str) -> ShaderModule {
    device.create_shader_module(ShaderModuleDescriptor {
        label: Some("radiance"),
        source: ShaderSource::Wgsl(source.into()),
    })
}

fn compute(device: &Device, module: &ShaderModule, constants: &[(&str, f64)]) -> ComputePipeline {
    compute_entry(device, module, constants, "main")
}

fn compute_entry(
    device: &Device,
    module: &ShaderModule,
    constants: &[(&str, f64)],
    entry: &str,
) -> ComputePipeline {
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("radiance"),
        layout: None,
        module,
        entry_point: Some(entry),
        compilation_options: PipelineCompilationOptions {
            constants,
            ..Default::default()
        },
        cache: None,
    })
}

impl Pipelines {
    pub fn resolve(&self, filtered: bool) -> &ComputePipeline {
        if filtered {
            &self.filtered
        } else {
            &self.resolve
        }
    }

    pub fn new(device: &Device) -> Self {
        let [insert, trace, merge, merge_far, irradiance, resolve, args, neighbors] =
            sources().map(|s| module(device, &s));
        Self {
            insert: compute(device, &insert, &[]),
            trace: compute(device, &trace, &[]),
            merge: [
                compute(device, &merge, &[("LEVEL", 0.)]),
                compute(device, &merge, &[("LEVEL", 1.)]),
                compute(device, &merge_far, &[]),
            ],
            irradiance: compute(device, &irradiance, &[]),
            resolve: compute(device, &resolve, &[]),
            filtered: compute_entry(device, &resolve, &[], "filtered"),
            args: compute(device, &args, &[]),
            neighbors: [0., 1.].map(|level| compute(device, &neighbors, &[("LEVEL", level)])),
        }
    }

    pub fn groups(
        &self,
        device: &Device,
        b: &Buffers,
        grid: &VoxelGrid,
        geometry: &GeometryInputs<'_>,
        screen: &Screen,
        filtered: bool,
    ) -> Groups {
        let resource = |binding: u32| -> BindingResource<'_> {
            match binding {
                0 => b.uniforms.as_entire_binding(),
                1 => BindingResource::TextureView(geometry.depth),
                20 => BindingResource::TextureView(geometry.albedo),
                2 => b.keys.as_entire_binding(),
                3 => b.values.as_entire_binding(),
                4 => b.counters.as_entire_binding(),
                5 => b.probes.as_entire_binding(),
                6 => grid.slots().as_entire_binding(),
                7 => grid.cells().as_entire_binding(),
                8 => b.bins.as_entire_binding(),
                9 => b.previous.as_entire_binding(),
                10 => b.was.as_entire_binding(),
                11 => b.merged.as_entire_binding(),
                13 => BindingResource::TextureView(screen.previous()),
                14 => BindingResource::TextureView(screen.current()),
                16 => b.near.as_entire_binding(),
                17 => b.args.as_entire_binding(),
                18 => grid.materials().as_entire_binding(),
                19 => b.frame_terms.as_entire_binding(),
                _ => b.lit.as_entire_binding(),
            }
        };
        // 自动推导的布局只含各步实际用到的绑定，清单要逐一对上。
        let group = |layout: BindGroupLayout, bindings: &[u32]| {
            let entries: Vec<_> = bindings
                .iter()
                .map(|&binding| BindGroupEntry {
                    binding,
                    resource: resource(binding),
                })
                .collect();
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("radiance"),
                layout: &layout,
                entries: &entries,
            })
        };
        let of =
            |p: &ComputePipeline, bindings: &[u32]| group(p.get_bind_group_layout(0), bindings);
        Groups {
            insert: of(&self.insert, &[0, 1, 2, 3, 4, 5]),
            trace: of(&self.trace, &[0, 1, 2, 3, 6, 7, 8, 9, 10, 18]),
            merge: [
                of(&self.merge[0], &[5, 8, 11, 16]),
                of(&self.merge[1], &[5, 8, 11, 16]),
                of(&self.merge[2], &[8, 11]),
            ],
            args: of(&self.args, &[0, 4, 17, 19]),
            neighbors: [0, 1].map(|i| of(&self.neighbors[i], &[2, 3, 5, 16])),
            irradiance: of(&self.irradiance, &[0, 5, 6, 7, 9, 10, 11, 12, 19]),
            resolve: if filtered {
                of(&self.filtered, &[0, 1, 2, 3, 12, 13, 14, 20])
            } else {
                of(&self.resolve, &[0, 1, 2, 3, 12, 13, 14])
            },
        }
    }
}

#[cfg(test)]
mod merge_tests;

#[cfg(test)]
mod shader_tests {
    use mw_graphics::shader_check::{unlisted, validate};
    use std::path::Path;

    #[test]
    fn every_shader_is_valid() {
        let sources = super::sources();
        for (i, source) in sources.iter().enumerate() {
            validate(source).unwrap_or_else(|e| panic!("第 {i} 份：\n{e}"));
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let missing = unlisted(&src, &sources).expect("读源码目录");
        assert!(
            missing.is_empty(),
            "这些着色器没有登记到清单里：{missing:?}"
        );
    }
}
