//! 把样本的原始文件装回引擎同样格式的贴图。深度贴图不能直接写，用一遍全屏绘制填进去。

use mw_graphics::{UpscaleInputs, Upscaler};
use mw_lab_neural::{Correct, Weights};
use serde_json::Value;
use std::path::Path;
use wgpu::*;
mod run;

const DEPTH: &str = "
@group(0) @binding(0) var source: texture_2d<f32>;
@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fragment(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
    return textureLoad(source, vec2i(at.xy), 0).x;
}";

/// 代替通用超分：把样本给的结果拷进去。
pub struct Given {
    source: Texture,
}

impl Upscaler for Given {
    fn resize(&mut self, _: &Queue, _: [u32; 2], _: [u32; 2]) {}

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        inputs: &UpscaleInputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        encoder.copy_texture_to_texture(
            self.source.as_image_copy(),
            inputs.result.as_image_copy(),
            self.source.size(),
        );
        Ok(None)
    }
}

pub struct Rig {
    pub device: Device,
    pub queue: Queue,
    render: [u32; 2],
    display: [u32; 2],
    color: Texture,
    depth: Texture,
    raw_depth: Texture,
    motion: Texture,
    reactive: Texture,
    exposure: Texture,
    result: Texture,
    general: Texture,
    fill: RenderPipeline,
    validation: std::cell::RefCell<Option<ErrorScopeGuard>>,
}

fn size(v: &Value) -> [u32; 2] {
    [v[0].as_u64().unwrap() as u32, v[1].as_u64().unwrap() as u32]
}

fn number(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}

impl Rig {
    pub fn new(meta: &Value) -> Self {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .unwrap();
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let render = size(&meta["render"]);
        let display = render.map(|v| v * 2);
        let make = |s: [u32; 2], format, usage| {
            device.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width: s[0],
                    height: s[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let load = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(DEPTH.into()),
        });
        let fill = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            color: make(render, TextureFormat::Rgba16Float, load),
            depth: make(
                render,
                TextureFormat::Depth32Float,
                TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            ),
            raw_depth: make(render, TextureFormat::R32Float, load),
            motion: make(render, TextureFormat::Rg16Float, load),
            reactive: make(render, TextureFormat::R8Unorm, load),
            exposure: make([1, 1], TextureFormat::R16Float, load),
            general: make(
                display,
                TextureFormat::Rgba16Float,
                load | TextureUsages::COPY_SRC,
            ),
            result: make(
                display,
                TextureFormat::Rgba16Float,
                TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC,
            ),
            fill,
            render,
            display,
            validation: std::cell::RefCell::new(Some(validation)),
            device,
            queue,
        }
    }

    pub async fn scope_error(&self) -> Option<Error> {
        let scope = self.validation.borrow_mut().take()?;
        scope.pop().await
    }

    /// 装好网络并按样本尺寸准备。
    pub fn net(&self, weights: &Weights) -> Correct {
        let given = Box::new(Given {
            source: self.general.clone(),
        });
        let mut net = Correct::new(&self.device, &self.queue, weights, true, Ok(given)).unwrap();
        net.resize(&self.queue, self.render, self.display);
        net
    }

    fn write(&self, texture: &Texture, bytes: &[u8]) {
        let s = texture.size();
        let row = bytes.len() as u32 / s.height;
        self.queue.write_texture(
            texture.as_image_copy(),
            bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
            s,
        );
    }
}
