//! 第一人称手部模型的不透明与半透明双管线，共用同一显式绑定布局。
use super::pipelines::SOURCE;
use super::HandVertex;
use wgpu::*;

/// 同一套绑定布局下的不透明管线（写深度）和半透明管线（预乘混合、不写深度）。
pub(super) struct ModelPipelines {
    pub layout: BindGroupLayout,
    pub opaque: RenderPipeline,
    pub translucent: RenderPipeline,
}

fn bind_group_layout(device: &Device, layered: bool) -> BindGroupLayout {
    let entry = |binding, visibility, ty| BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let uniform = |visibility| {
        entry(
            0,
            visibility,
            BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        )
    };
    let mut entries = vec![
        uniform(ShaderStages::VERTEX_FRAGMENT),
        BindGroupLayoutEntry {
            binding: 1,
            ..uniform(ShaderStages::FRAGMENT)
        },
    ];
    if layered {
        entries.push(BindGroupLayoutEntry {
            binding: 2,
            ..uniform(ShaderStages::FRAGMENT)
        });
        entries.push(entry(
            3,
            ShaderStages::FRAGMENT,
            BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: false },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
        ));
    }
    entries.push(entry(
        4,
        ShaderStages::FRAGMENT,
        BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2Array,
            multisampled: false,
        },
    ));
    entries.push(entry(
        5,
        ShaderStages::FRAGMENT,
        BindingType::Sampler(SamplerBindingType::Filtering),
    ));
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("hand"),
        entries: &entries,
    })
}

pub(super) fn model_pair(device: &Device, format: TextureFormat, samples: u32) -> ModelPipelines {
    let layered = samples != 1;
    let layout = bind_group_layout(device, layered);
    let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("hand"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("hand"),
        source: ShaderSource::Wgsl(SOURCE.into()),
    });
    let attributes =
        vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32];
    let make = |translucent: bool| {
        let mut constants = Vec::with_capacity(2);
        if format.is_srgb() {
            constants.push(("to_linear", 1.));
        }
        constants.push(("translucent", f64::from(u8::from(translucent))));
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(if translucent {
                "hand translucent"
            } else {
                "hand"
            }),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<HandVertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &attributes,
                }],
                compilation_options: Default::default(),
            },
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(!translucent),
                depth_compare: Some(CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some(if layered { "fs" } else { "direct" }),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: translucent.then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
            }),
            cache: None,
            multiview_mask: None,
        })
    };
    ModelPipelines {
        layout,
        opaque: make(false),
        translucent: make(true),
    }
}
