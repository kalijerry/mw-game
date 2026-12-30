//! 当前主相机的屏幕反射最近深度。与第一遍不透明绘制的遮挡剔除资源分开。
use std::borrow::Cow;
use wgpu::*;

pub(in crate::voxel) const BINDING: u32 = 17;

#[derive(Clone)]
pub(in crate::voxel) struct Layout {
    pub fallback: TextureView,
    pipeline: ComputePipeline,
}

pub(super) struct Tiles {
    pub view: TextureView,
    group: BindGroup,
    dispatch: [u32; 2],
}

pub(in crate::voxel) fn enabled(device: &Device) -> bool {
    // 打光和雾的布局已有 19 张片元贴图。给反射层另留一个槽。
    std::env::var_os("MW_SSR_HIZ").is_some_and(|v| v == "1")
        && device.limits().max_sampled_textures_per_shader_stage >= 20
}

/// 实验路径关闭或设备绑定槽不足时，整个打光通道沿用原布局。
pub(in crate::voxel) fn shader_source(source: &str, enabled: bool) -> Cow<'_, str> {
    if enabled {
        return Cow::Borrowed(source);
    }
    source.replace(
        include_str!("../shaders/top/reflection_hiz.wgsl"),
        "fn reflection_hiz_active() -> bool { return false; }\n\
         fn reflection_hiz_clear(s: vec3<f32>, end: vec3<f32>, size: vec2<f32>, slack: f32) -> bool { return false; }\n",
    )
    .into()
}

fn texture(device: &Device, [width, height]: [u32; 2], usage: TextureUsages) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("reflection depth tiles"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R32Float,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl Layout {
    pub fn new(device: &Device) -> Option<Self> {
        if !enabled(device) {
            return None;
        }
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("reflection depth build"),
            source: ShaderSource::Wgsl(include_str!("../shaders/reflection_depth.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("reflection depth build"),
            layout: None,
            module: &module,
            entry_point: Some("build_reflection_depth"),
            compilation_options: Default::default(),
            cache: None,
        });
        Some(Self {
            fallback: texture(device, [1, 1], TextureUsages::TEXTURE_BINDING),
            pipeline,
        })
    }

    pub(super) fn tiles(&self, device: &Device, size: [u32; 2], depth: &TextureView) -> Tiles {
        let [fine_width, fine_height] = size.map(|v| v.div_ceil(4));
        let dispatch = size.map(|v| v.div_ceil(16));
        let view = texture(
            device,
            [fine_width, fine_height + dispatch[1]],
            TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
        );
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("reflection depth tiles"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(depth),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&view),
                },
            ],
        });
        Tiles {
            view,
            group,
            dispatch,
        }
    }

    pub(super) fn record(&self, encoder: &mut CommandEncoder, tiles: &Tiles) {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("reflection depth build"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &tiles.group, &[]);
        pass.dispatch_workgroups(tiles.dispatch[0], tiles.dispatch[1], 1);
    }
}

#[test]
fn disabled_shader_uses_original_bindings() {
    use crate::voxel::pack::ShaderPack;
    use wgpu::naga::front::wgsl;
    use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

    let mut pack = ShaderPack::builtin_top();
    assert!(shader_source(&pack.source, true).contains("reflection_depth_map"));
    pack.source = shader_source(&pack.source, false).into_owned();
    for dual in [false, true] {
        let source = pack.compiled(dual);
        assert!(!source.contains("reflection_depth_map"));
        let module =
            wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    }
}
