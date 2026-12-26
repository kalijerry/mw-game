//! 通用超分的固定变体。普通步骤直接让 wgpu 校验并反射布局，金字塔显式指定布局。
use wgpu::*;
use wgpu_ffx_shaders_spv::fsr3upscaler::*;

pub(super) struct Passes {
    pub clear: Pass,
    pub prepare: Pass,
    pub luma: Pass,
    pub shading: Pass,
    pub change: Pass,
    pub react: Pass,
    pub instability: Pass,
    pub accumulate: Pass,
    pub before_sharpen: Pass,
    pub sharpen: Pass,
}

impl Passes {
    pub fn new(d: &Device, linear: bool) -> Result<Self, String> {
        let shaders = choose_shaders(
            if linear {
                Fsr3upscalerOptionHdrColorInput::On
            } else {
                Fsr3upscalerOptionHdrColorInput::Off
            },
            Fsr3upscalerOptionInvertedDepth::Off,
            Fsr3upscalerOptionJitteredMotionVectors::Off,
            Fsr3upscalerOptionLowResolutionMotionVectors::On,
            Fsr3upscalerOptionReprojectUseLanczosType::Off,
            Half::Off,
            Wave64::Off,
        );
        let normal = |label, bytes| Pass::checked(d, label, util::make_spirv(bytes));
        let clear = ShaderSource::Wgsl(
            r#"
            @group(0) @binding(0) var<storage, read_write> depth: array<f32>;
            @compute @workgroup_size(128)
            fn main(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) grid: vec3u) {
                let base = (id.x + id.y * grid.x * 128u) * 4u;
                for (var j = base; j < min(base + 4u, arrayLength(&depth)); j++) {
                    depth[j] = 1.0;
                }
            }
        "#
            .into(),
        );
        Ok(Self {
            clear: Pass::checked(d, "clear previous depth", clear)?,
            prepare: normal("prepare inputs", shaders.prepare_inputs)?,
            luma: Pass::pyramid(d, "luminance pyramid", shaders.luma_pyramid, 2)?,
            shading: Pass::pyramid(d, "shading pyramid", shaders.shading_change_pyramid, 4)?,
            change: normal("shading change", shaders.shading_change)?,
            react: normal("reactivity", shaders.prepare_reactivity)?,
            instability: normal("luminance stability", shaders.luma_instability)?,
            accumulate: normal("accumulate", shaders.accumulate)?,
            before_sharpen: normal("accumulate for sharpening", shaders.accumulate_sharpen)?,
            sharpen: normal("sharpen", shaders.rcas)?,
        })
    }
}

pub(super) struct Pass {
    pipeline: ComputePipeline,
    layout: BindGroupLayout,
}

impl Pass {
    fn checked(d: &Device, name: &str, source: ShaderSource<'_>) -> Result<Self, String> {
        let module = crate::guarded(d, || {
            d.create_shader_module(ShaderModuleDescriptor {
                label: Some(name),
                source,
            })
        })?;
        Self::compile(d, name, &module, None)
    }

    fn pyramid(d: &Device, name: &str, bytes: &[u8], inputs: u32) -> Result<Self, String> {
        let source = super::pyramid::pyramid_hlsl(&util::make_spirv_raw(bytes), inputs)?;
        // SAFETY: 只接收锁定版本的内置计算着色器。转换时核对一致性声明和入口，
        // 这里和调度使用同一套连续寄存器布局，保留未写入的下采样层。
        let module = unsafe {
            d.create_shader_module_passthrough(ShaderModuleDescriptorPassthrough {
                label: Some(name),
                num_workgroups: (256, 1, 1),
                hlsl: Some(source.into()),
                ..Default::default()
            })
        };
        let entries: Vec<_> = (0..12)
            .map(|binding| BindGroupLayoutEntry {
                binding,
                visibility: ShaderStages::COMPUTE,
                count: None,
                ty: pyramid_binding(binding, inputs),
            })
            .collect();
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some(name),
            entries: &entries,
        });
        Self::compile(d, name, &module, Some(layout))
    }

    fn compile(
        d: &Device,
        name: &str,
        module: &ShaderModule,
        layout: Option<BindGroupLayout>,
    ) -> Result<Self, String> {
        let explicit = layout.as_ref().map(|bgl| {
            d.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[Some(bgl)],
                immediate_size: 0,
            })
        });
        let pipeline = crate::guarded(d, || {
            d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: explicit.as_ref(),
                module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            })
        })?;
        let layout = layout.unwrap_or_else(|| pipeline.get_bind_group_layout(0));
        Ok(Self { pipeline, layout })
    }

    pub fn run(
        &self,
        d: &Device,
        pass: &mut ComputePass<'_>,
        [x, y]: [u32; 2],
        bindings: &[(u32, BindingResource<'_>)],
    ) {
        let entries: Vec<_> = bindings
            .iter()
            .map(|(binding, res)| BindGroupEntry {
                binding: *binding,
                resource: res.clone(),
            })
            .collect();
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(x, y, 1);
    }
}

fn pyramid_binding(binding: u32, inputs: u32) -> BindingType {
    if binding < inputs {
        BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: false },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        }
    } else if binding == inputs || binding == 11 {
        BindingType::Buffer {
            ty: if binding == 11 {
                BufferBindingType::Uniform
            } else {
                BufferBindingType::Storage { read_only: false }
            },
            has_dynamic_offset: false,
            min_binding_size: None,
        }
    } else {
        BindingType::StorageTexture {
            access: StorageTextureAccess::ReadWrite,
            format: match (inputs, binding) {
                (2, 3) => TextureFormat::Rgba32Float,
                (2, 10) => TextureFormat::R16Float,
                _ => TextureFormat::Rg16Float,
            },
            view_dimension: TextureViewDimension::D2,
        }
    }
}
