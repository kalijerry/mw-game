//! 把烟火场画进最高档的几何贴图，再给四周的地面补上火光和烟影。
use crate::field::{Field, CELLS, NX, NY, NZ};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_graphics::effect::{FrameInputs, GeometryInputs, SceneEffect, SceneInputs};
use std::sync::{Arc, Mutex};
use wgpu::util::DeviceExt;
use wgpu::*;

pub const ID: &str = "blast";
const BURSTS: usize = 32;
const FUSES: usize = 4;
const LAMPS: usize = 8;

/// 炸过的地方，用来熏黑地面。
#[derive(Clone, Copy, Debug)]
pub struct Burst {
    pub at: Vec3,
    pub reach: f32,
    pub age: f32,
}

/// 正在烧的引信：炸药方块的最小角，烧到几成。
#[derive(Clone, Copy, Debug)]
pub struct Fuse {
    pub at: Vec3,
    pub burnt: f32,
}

/// 一粒火星或一小块亮着的东西。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Spark {
    pub at: [f32; 3],
    pub half: f32,
    /// 显示空间的颜色和亮度。
    pub color: [f32; 4],
}

/// 一帧要画的东西。
#[derive(Default)]
pub struct Shared {
    /// 换过内容才重新上传。
    pub packed: Option<crate::light::Packed>,
    pub origin: Vec3,
    pub cell: f32,
    pub on: bool,
    pub time: f32,
    pub flash: f32,
    pub sun_share: f32,
    pub bursts: Vec<Burst>,
    pub fuses: Vec<Fuse>,
    pub sparks: Vec<Spark>,
}

impl Shared {
    pub fn show(&mut self, field: &Field) {
        self.packed = Some(field.pack());
        (self.origin, self.cell, self.on) = (field.origin, field.cell, true);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    eye_proj: [f32; 16],
    inv: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    /// 场的最小角和格子边长，相对渲染原点。
    origin: [f32; 4],
    /// 炸点数、引信数、灯数、闪光。
    counts: [f32; 4],
    bursts: [[f32; 4]; BURSTS],
    ages: [[f32; 4]; BURSTS],
    fuses: [[f32; 4]; FUSES],
    lamps: [[f32; 4]; LAMPS],
    size: [f32; 4],
}

struct Volumes {
    a: Texture,
    b: Texture,
    coarse: Texture,
}

pub struct BlastFx {
    shared: Arc<Mutex<Shared>>,
    source: String,
    module: ShaderModule,
    volumes: Volumes,
    noise: TextureView,
    smooth: Sampler,
    uniform: Buffer,
    sparks: Buffer,
    layout: BindGroupLayout,
    views: BindGroupLayout,
    scorch: RenderPipeline,
    smoke: RenderPipeline,
    spark: RenderPipeline,
    ground: Option<(TextureFormat, RenderPipeline)>,
    group: BindGroup,
    kept: Option<BindGroup>,
    lamps: Vec<[f32; 4]>,
    many: u32,
}

const LAYERS: [TextureFormat; 4] = [
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgb10a2Unorm,
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgba8Unorm,
];
const MAX_SPARKS: usize = 4096;
/// 粗格边长，场里的格数。
const BRICK: usize = 4;

fn volume(device: &Device, size: [usize; 3], format: TextureFormat) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("blast volume"),
        size: Extent3d {
            width: size[0] as u32,
            height: size[1] as u32,
            depth_or_array_layers: size[2] as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D3,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn fill(queue: &Queue, texture: &Texture, bytes: &[u8], each: u32) {
    let size = texture.size();
    queue.write_texture(
        texture.as_image_copy(),
        bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * each),
            rows_per_image: Some(size.height),
        },
        size,
    );
}

/// 首尾相接的噪声，三种粗细叠在一起。
fn noise_bytes() -> Vec<u8> {
    const N: usize = 32;
    let hash = |x: usize, y: usize, z: usize, s: u32| {
        let mut h = (x as u32).wrapping_mul(0x8da6_b343)
            ^ (y as u32).wrapping_mul(0xd816_3841)
            ^ (z as u32).wrapping_mul(0xcb1a_b31f)
            ^ s.wrapping_mul(0x9e37_79b9);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.
    };
    let value = |p: [f32; 3], n: usize, s: u32| {
        let q = p.map(|v| v * n as f32);
        let c = q.map(|v| v.floor() as usize);
        let f: [f32; 3] = std::array::from_fn(|i| {
            let t = q[i] - c[i] as f32;
            t * t * (3. - 2. * t)
        });
        let mut sum = 0.;
        for k in 0..8usize {
            let b = [k & 1, k >> 1 & 1, k >> 2];
            let w: f32 = (0..3).map(|i| if b[i] == 1 { f[i] } else { 1. - f[i] }).product();
            sum += w * hash((c[0] + b[0]) % n, (c[1] + b[1]) % n, (c[2] + b[2]) % n, s);
        }
        sum
    };
    let mut out = Vec::with_capacity(N * N * N);
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let p = [x, y, z].map(|v| v as f32 / N as f32);
                let puff = |n, s| 1. - (2. * value(p, n, s) - 1.).abs();
                let v = 0.55 * puff(4, 1) + 0.3 * puff(8, 2) + 0.15 * value(p, 16, 3);
                out.push((v * 255.) as u8);
            }
        }
    }
    out
}

fn read_source() -> String {
    std::env::var("MW_BLAST_WGSL")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| include_str!("blast.wgsl").into())
}

impl BlastFx {
    pub fn new(device: &Device, shared: Arc<Mutex<Shared>>) -> Self {
        let source = read_source();
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("blast"),
            source: ShaderSource::Wgsl(source.clone().into()),
        });
        let both = ShaderStages::VERTEX_FRAGMENT;
        let picture = |binding, dimension, sample_type| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type,
                view_dimension: dimension,
                multisampled: false,
            },
            count: None,
        };
        let soft = TextureSampleType::Float { filterable: true };
        let hard = TextureSampleType::Float { filterable: false };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("blast"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: both,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                picture(1, TextureViewDimension::D3, soft),
                picture(2, TextureViewDimension::D3, soft),
                picture(3, TextureViewDimension::D3, soft),
                picture(4, TextureViewDimension::D3, soft),
                BindGroupLayoutEntry {
                    binding: 5,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let flat = TextureViewDimension::D2;
        let views = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("blast views"),
            entries: &[
                picture(0, flat, TextureSampleType::Depth),
                picture(1, flat, hard),
                picture(2, flat, hard),
                picture(3, flat, hard),
            ],
        });
        let pipes = |groups: &[Option<&BindGroupLayout>]| {
            device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("blast"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let (one, two) = (pipes(&[Some(&layout)]), pipes(&[Some(&layout), Some(&views)]));
        let make = |layout: &PipelineLayout, vs: &str, fs: &str, targets: &[Option<ColorTargetState>], depth: bool, buffers: &[VertexBufferLayout]| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    buffers,
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: depth.then(|| DepthStencilState {
                    format: mw_graphics::DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets,
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let solid = LAYERS.map(|f| Some(f.into()));
        let blend = |src, dst| BlendState {
            color: BlendComponent {
                src_factor: src,
                dst_factor: dst,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent::REPLACE,
        };
        let scorch = [
            Some(ColorTargetState {
                format: LAYERS[0],
                blend: Some(blend(BlendFactor::Dst, BlendFactor::Zero)),
                write_mask: ColorWrites::COLOR,
            }),
            Some(ColorTargetState {
                format: LAYERS[2],
                blend: Some(blend(BlendFactor::One, BlendFactor::One)),
                write_mask: ColorWrites::BLUE,
            }),
        ];
        let rows = vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let each = [VertexBufferLayout {
            array_stride: std::mem::size_of::<Spark>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &rows,
        }];
        let scorch = make(&two, "full_vs", "scorch_fs", &scorch, false, &[]);
        let smoke = make(&one, "full_vs", "smoke_fs", &solid, true, &[]);
        let spark = make(&one, "spark_vs", "spark_fs", &solid, true, &each);
        let size = [NX, NY, NZ];
        let volumes = Volumes {
            a: volume(device, size, TextureFormat::Rgba8Unorm),
            b: volume(device, size, TextureFormat::Rgba8Unorm),
            coarse: volume(device, size.map(|n| n / BRICK), TextureFormat::R8Unorm),
        };
        let uniform = device.create_buffer(&BufferDescriptor {
            label: Some("blast"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let smooth = device.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            address_mode_w: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let noise = volume(device, [32; 3], TextureFormat::R8Unorm).create_view(&Default::default());
        let bind = |binding, resource| BindGroupEntry { binding, resource };
        let shown = |t: &Texture| t.create_view(&Default::default());
        let (va, vb, vc) = (shown(&volumes.a), shown(&volumes.b), shown(&volumes.coarse));
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("blast"),
            layout: &layout,
            entries: &[
                bind(0, uniform.as_entire_binding()),
                bind(1, BindingResource::TextureView(&va)),
                bind(2, BindingResource::TextureView(&vb)),
                bind(3, BindingResource::TextureView(&vc)),
                bind(4, BindingResource::TextureView(&noise)),
                bind(5, BindingResource::Sampler(&smooth)),
            ],
        });
        let sparks = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("blast sparks"),
            contents: &vec![0; MAX_SPARKS * std::mem::size_of::<Spark>()],
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        });
        Self {
            shared,
            source,
            module,
            volumes,
            noise,
            smooth,
            uniform,
            sparks,
            layout,
            views,
            scorch,
            smoke,
            spark,
            ground: None,
            group,
            kept: None,
            lamps: Vec::new(),
            many: 0,
        }
    }

    fn upload(&mut self, queue: &Queue, frame: &FrameInputs) -> bool {
        let shared = self.shared.clone();
        let mut s = shared.lock().unwrap();
        if !s.on {
            return false;
        }
        if let Some(p) = s.packed.take() {
            fill(queue, &self.volumes.a, bytemuck::cast_slice(&p.a), 4);
            fill(queue, &self.volumes.b, bytemuck::cast_slice(&p.b), 4);
            // 粗格记一块里最浓的，往外多看一格，因为画的时候会在格子之间取平滑值。
            let (cx, cy, cz) = (NX / BRICK, NY / BRICK, NZ / BRICK);
            let mut coarse = vec![0u8; CELLS / BRICK.pow(3)];
            for (i, m) in p.a.iter().enumerate() {
                let v = m[0].max(m[1]).max(m[2]);
                if v > 3 {
                    let q = [i % NX, i / NX % NY, i / (NX * NY)];
                    let lo = q.map(|v| v.saturating_sub(1) / BRICK);
                    let hi = [
                        ((q[0] + 1) / BRICK).min(cx - 1),
                        ((q[1] + 1) / BRICK).min(cy - 1),
                        ((q[2] + 1) / BRICK).min(cz - 1),
                    ];
                    for z in lo[2]..=hi[2] {
                        for y in lo[1]..=hi[1] {
                            for x in lo[0]..=hi[0] {
                                let c = &mut coarse[x + cx * (y + cy * z)];
                                *c = (*c).max(v);
                            }
                        }
                    }
                }
            }
            fill(queue, &self.volumes.coarse, &coarse, 1);
            self.lamps = p.lamps;
        }
        let shift = Vec3::new(frame.origin[0] as f32, 0., frame.origin[1] as f32);
        let near = |p: Vec3, w: f32| (p - shift).extend(w).to_array();
        let mut u = Uniform::zeroed();
        u.eye_proj = frame.eye_proj.to_cols_array();
        u.inv = frame.eye_proj.inverse().to_cols_array();
        u.eye = frame.eye.extend(s.time).to_array();
        u.sun = frame.sun.extend(s.sun_share).to_array();
        u.origin = near(s.origin, s.cell);
        let last = s.bursts.len().saturating_sub(BURSTS);
        for (i, b) in s.bursts[last..].iter().enumerate() {
            u.bursts[i] = near(b.at, b.reach);
            u.ages[i][0] = b.age;
        }
        for (i, f) in s.fuses.iter().take(FUSES).enumerate() {
            u.fuses[i] = near(f.at, f.burnt);
        }
        for (i, l) in self.lamps.iter().take(LAMPS).enumerate() {
            u.lamps[i] = near(Vec3::new(l[0], l[1], l[2]), l[3]);
        }
        u.counts = [
            s.bursts.len().min(BURSTS) as f32,
            s.fuses.len().min(FUSES) as f32,
            self.lamps.len().min(LAMPS) as f32,
            s.flash,
        ];
        u.size = [frame.size[0] as f32, frame.size[1] as f32, 0., 0.];
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let sparks: Vec<Spark> = s
            .sparks
            .iter()
            .take(MAX_SPARKS)
            .map(|k| Spark {
                at: (Vec3::from(k.at) - shift).to_array(),
                ..*k
            })
            .collect();
        self.many = sparks.len() as u32;
        queue.write_buffer(&self.sparks, 0, bytemuck::cast_slice(&sparks));
        true
    }
}

fn onto<'a>(view: &'a TextureView) -> Option<RenderPassColorAttachment<'a>> {
    Some(RenderPassColorAttachment {
        depth_slice: None,
        view,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Load,
            store: StoreOp::Store,
        },
    })
}

impl SceneEffect for BlastFx {
    fn prepare(&mut self, _: &Device, queue: &Queue, _: &mut CommandEncoder, _: &FrameInputs) {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| fill(queue, self.noise.texture(), &noise_bytes(), 1));
    }

    fn light(&mut self, device: &Device, queue: &Queue, encoder: &mut CommandEncoder, g: &GeometryInputs<'_>) {
        self.kept = None;
        if !self.upload(queue, &g.frame) {
            return;
        }
        let bind = |binding, view| BindGroupEntry {
            binding,
            resource: BindingResource::TextureView(view),
        };
        let views = |a, b, c| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("blast views"),
                layout: &self.views,
                entries: &[bind(0, g.depth), bind(1, a), bind(2, b), bind(3, c)],
            })
        };
        // 熏黑那遍正在写颜色层，只能读形状和材质。
        let reading = views(g.shape, g.shape, g.material);
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("blast scorch"),
                color_attachments: &[onto(g.albedo), onto(g.light)],
                ..Default::default()
            });
            pass.set_pipeline(&self.scorch);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_bind_group(1, &reading, &[]);
            pass.draw(0..3, 0..1);
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("blast smoke"),
            color_attachments: &[onto(g.albedo), onto(g.shape), onto(g.light), onto(g.material)],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: g.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.smoke);
        pass.draw(0..3, 0..1);
        if self.many > 0 {
            pass.set_pipeline(&self.spark);
            pass.set_vertex_buffer(0, self.sparks.slice(..));
            pass.draw(0..36, 0..self.many);
        }
        drop(pass);
        self.kept = Some(views(g.albedo, g.shape, g.material));
    }

    fn record(&mut self, device: &Device, _: &Queue, encoder: &mut CommandEncoder, scene: &SceneInputs<'_>) {
        let Some(kept) = &self.kept else { return };
        if self.ground.as_ref().is_none_or(|(f, _)| *f != scene.format) {
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("blast ground"),
                bind_group_layouts: &[Some(&self.layout), Some(&self.views)],
                immediate_size: 0,
            });
            // 结果 = 原来的画面 × a + rgb。
            let blend = BlendState {
                color: BlendComponent {
                    src_factor: BlendFactor::One,
                    dst_factor: BlendFactor::SrcAlpha,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent::REPLACE,
            };
            let made = device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("blast ground"),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &self.module,
                    entry_point: Some("full_vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &self.module,
                    entry_point: Some("ground_fs"),
                    targets: &[Some(ColorTargetState {
                        format: scene.format,
                        blend: Some(blend),
                        write_mask: ColorWrites::COLOR,
                    })],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            });
            self.ground = Some((scene.format, made));
        }
        let Some((_, pipeline)) = &self.ground else { return };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("blast ground"),
            color_attachments: &[onto(scene.color)],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_bind_group(1, kept, &[]);
        pass.draw(0..3, 0..1);
        let _ = (&self.source, &self.smooth);
    }
}
