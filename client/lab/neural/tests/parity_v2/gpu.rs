//! V2 数值对齐测试的 GPU 纹理与命令录制辅助。

use mw_graphics::{UpscaleInputs, Upscaler};
use mw_lab_neural::{TsrV2, Weights};
use serde_json::Value;
use std::path::Path;
use wgpu::*;

const DEPTH: &str = "
@group(0) @binding(0) var source: texture_2d<f32>;
@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fragment(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
    return textureLoad(source, vec2i(at.xy), 0).x;
}";

struct Given(Texture);

impl Upscaler for Given {
    fn resize(&mut self, _: &Queue, _: [u32; 2], _: [u32; 2]) {}
    fn record(
        &mut self,
        enc: &mut CommandEncoder,
        i: &UpscaleInputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        enc.copy_texture_to_texture(
            self.0.as_image_copy(),
            i.result.as_image_copy(),
            self.0.size(),
        );
        Ok(None)
    }
}

pub struct Harness {
    pub device: Device,
    pub queue: Queue,
    display: [u32; 2],
    color: Texture,
    raw_depth: Texture,
    depth: Texture,
    motion: Texture,
    reactive: Texture,
    exposure: Texture,
    general: Texture,
    result: Texture,
    fill: RenderPipeline,
    scope: std::cell::RefCell<Option<ErrorScopeGuard>>,
}

fn half(bits: u16) -> f32 {
    let (e, f) = ((bits >> 10) & 0x1f, f32::from(bits & 0x3ff));
    let m = if e == 0 {
        f * 2f32.powi(-24)
    } else {
        (1. + f / 1024.) * 2f32.powi(i32::from(e) - 15)
    };
    if bits & 0x8000 == 0 {
        m
    } else {
        -m
    }
}

fn write_tex(queue: &Queue, tex: &Texture, bytes: &[u8]) {
    let s = tex.size();
    let row = bytes.len() as u32 / s.height;
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(row),
        rows_per_image: None,
    };
    queue.write_texture(tex.as_image_copy(), bytes, layout, s);
}

impl Harness {
    pub fn new(render: [u32; 2]) -> Self {
        let display = render.map(|v| v * 2);
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let info = adapter.get_info();
        println!("adapter={} backend={:?}", info.name, info.backend);
        let desc = DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&desc)).unwrap();
        let scope = device.push_error_scope(ErrorFilter::Validation);
        let mk = |s: [u32; 2], format, usage| {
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
        let depth_state = DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        };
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
            depth_stencil: Some(depth_state),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            color: mk(render, TextureFormat::Rgba16Float, load),
            raw_depth: mk(render, TextureFormat::R32Float, load),
            depth: mk(
                render,
                TextureFormat::Depth32Float,
                TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            ),
            motion: mk(render, TextureFormat::Rg16Float, load),
            reactive: mk(render, TextureFormat::R8Unorm, load),
            exposure: mk([1, 1], TextureFormat::R16Float, load),
            general: mk(
                display,
                TextureFormat::Rgba16Float,
                load | TextureUsages::COPY_SRC,
            ),
            result: mk(
                display,
                TextureFormat::Rgba16Float,
                TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC,
            ),
            fill,
            display,
            scope: std::cell::RefCell::new(Some(scope)),
            device,
            queue,
        }
    }

    pub fn build(&self, weights: &Weights, correct: bool, render: [u32; 2]) -> TsrV2 {
        let mut net = if correct {
            let general = Ok(Box::new(Given(self.general.clone())) as Box<dyn Upscaler>);
            TsrV2::new_correct(&self.device, &self.queue, weights, true, general).unwrap()
        } else {
            TsrV2::new_scratch(&self.device, &self.queue, weights, true).unwrap()
        };
        net.resize(&self.queue, render, self.display);
        net
    }

    pub fn run(&self, net: &mut TsrV2, dir: &Path, meta: &Value, frame: &Value) -> Vec<f32> {
        let rd = |n| std::fs::read(dir.join(n)).unwrap();
        write_tex(&self.queue, &self.color, &rd("color.rgba16f"));
        write_tex(&self.queue, &self.raw_depth, &rd("depth.f32"));
        write_tex(&self.queue, &self.motion, &rd("motion.rg16f"));
        write_tex(&self.queue, &self.reactive, &rd("reactive.r8"));
        write_tex(&self.queue, &self.general, &rd("general.rgba16f"));
        write_tex(&self.queue, &self.exposure, &0x3a00u16.to_le_bytes());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let dv = self.depth.create_view(&Default::default());
            let rv = self.raw_depth.create_view(&Default::default());
            let bg = self.device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.fill.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&rv),
                }],
            });
            let att = RenderPassDepthStencilAttachment {
                view: &dv,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            };
            let mut rp = enc.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(att),
                ..Default::default()
            });
            rp.set_pipeline(&self.fill);
            rp.set_bind_group(0, &bg, &[]);
            rp.draw(0..3, 0..1);
        }
        let jitter = [
            frame["jitter"][0].as_f64().unwrap() as f32,
            frame["jitter"][1].as_f64().unwrap() as f32,
        ];
        let inp = UpscaleInputs {
            color: &self.color,
            exposure: Some(&self.exposure),
            depth: &self.depth,
            motion: &self.motion,
            reactive: &self.reactive,
            result: &self.result,
            reprojection: [0.; 16],
            jitter,
            near: meta["near"].as_f64().unwrap() as f32,
            far: meta["far"].as_f64().unwrap() as f32,
            fovy: 1.,
            delta_ms: 1000. / 60.,
            sharpness: 0.,
            reset: frame["reset"].as_bool().unwrap(),
            moving: true,
        };
        net.record(&mut enc, &inp).unwrap();
        let [w, h] = self.display;
        let row = (w * 8).next_multiple_of(256);
        let back = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let info = TexelCopyBufferInfo {
            buffer: &back,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        };
        enc.copy_texture_to_buffer(self.result.as_image_copy(), info, self.result.size());
        self.queue.submit([enc.finish()]);
        back.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        self.device.poll(PollType::wait_indefinitely()).unwrap();
        let light = meta["exposure"].as_f64().unwrap() as f32;
        let data = back.slice(..).get_mapped_range();
        let mut out = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for px in data[(y * row) as usize..][..(w * 8) as usize].chunks_exact(8) {
                for c in 0..3 {
                    let x = half(u16::from_le_bytes([px[2 * c], px[2 * c + 1]])).max(0.) * light;
                    out.push((x / (1. + x)).powf(1. / 2.2));
                }
            }
        }
        out
    }

    pub fn validation_error(&self) -> Option<Error> {
        pollster::block_on(self.scope.borrow_mut().take()?.pop())
    }
}
