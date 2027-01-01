//! 默认的生成器：按运动信息将刚画完的一帧外推到指定时刻，不等下一帧，所以不压后真实帧。
//!
//! 两步计算加一步绘制，只用核心规范的功能，各图形后端通用：
//!
//! 1. `land`：每个像素按自己的运动外推到落点，落点上只留最近的深度；
//! 2. `claim`：深度与落点一致的像素把自己的运动写进去；
//! 3. `fs`：每个输出像素取落点上的运动，回到真实帧取颜色。没有像素落到的地方是刚露出来的背景，
//!    先找邻近的表面，再向空洞另一侧看最多 32 个绘制像素。沿行列收回到较远表面的边沿，
//!    延伸边沿颜色，保留条纹沿边的采样位置。
//!
//! 已知简化：假定整个间隔里运动不变，突然转向时越往后越容易偏；倒影、影子和半透明跟着所在表面走；
//! 画面外没有真实数据，按越界距离在画面内侧取平均，减轻快速转头时的色条。

use super::{FrameGenerator, GenerateInputs};
use bytemuck::{Pod, Zeroable};
use wgpu::*;

/// 与 `extrapolate.wgsl` 的 `Params` 一致。
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct Params {
    render: [u32; 2],
    display: [f32; 2],
    ahead: f32,
    pad: f32,
}

// 同一次提交前的多次队列写入都会先于绘制生效，每个相位需要自己的参数。
struct Phase {
    uniform: Buffer,
    last: Option<Params>,
}

/// 落点上的深度和运动，每个绘制像素各四字节。
struct Landed {
    render: [u32; 2],
    depths: Buffer,
    motions: Buffer,
}

/// 按运动外推的生成器。
pub struct Extrapolator {
    module: ShaderModule,
    land: ComputePipeline,
    claim: ComputePipeline,
    draw: Option<(TextureFormat, RenderPipeline)>,
    phases: Vec<Phase>,
    sampler: Sampler,
    landed: Option<Landed>,
}

impl Extrapolator {
    /// 默认在两张真实帧之间生成一张画面。
    pub fn new(device: &Device) -> Self {
        Self::with_factor(device, 2)
    }

    /// 倍数含真实帧，限制在 2 至 4。落点缓冲由各相位顺序复用。
    pub fn with_factor(device: &Device, factor: usize) -> Self {
        let module = device.create_shader_module(include_wgsl!("extrapolate.wgsl"));
        let compute = |name| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            land: compute("land"),
            claim: compute("claim"),
            draw: None,
            phases: (1..factor.clamp(2, 4))
                .map(|_| Phase {
                    uniform: device.create_buffer(&BufferDescriptor {
                        label: Some("frame generation"),
                        size: size_of::<Params>() as u64,
                        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    last: None,
                })
                .collect(),
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            landed: None,
            module,
        }
    }

    fn pipeline(&self, device: &Device, format: TextureFormat) -> RenderPipeline {
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("frame generation"),
            layout: None,
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some("fs"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    }
}

impl Landed {
    fn new(device: &Device, render: [u32; 2]) -> Self {
        let buffer = |label| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: u64::from(render[0]) * u64::from(render[1]) * 4,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            render,
            depths: buffer("landed depth"),
            motions: buffer("landed motion"),
        }
    }
}

impl FrameGenerator for Extrapolator {
    fn max_generated(&self) -> usize {
        self.phases.len()
    }

    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        i: &GenerateInputs<'_>,
        out: &TextureView,
    ) -> Result<Option<CommandBuffer>, String> {
        self.record_phase(device, queue, encoder, i, out, 0)
    }

    fn record_phase(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        i: &GenerateInputs<'_>,
        out: &TextureView,
        phase: usize,
    ) -> Result<Option<CommandBuffer>, String> {
        if phase >= self.phases.len() {
            return Err("插帧相位超出已配置的范围".into());
        }
        if self.landed.as_ref().is_none_or(|l| l.render != i.render) {
            self.landed = Some(Landed::new(device, i.render));
        }
        if self.draw.as_ref().is_none_or(|(f, _)| *f != i.format) {
            self.draw = Some((i.format, self.pipeline(device, i.format)));
        }
        let (Some(landed), Some((_, draw))) = (&self.landed, &self.draw) else {
            return Err("插帧的贴图没有备好".into());
        };
        let params = Params {
            render: i.render,
            display: i.display.map(|v| v as f32),
            ahead: i.ahead,
            pad: 0.,
        };
        let slot = &mut self.phases[phase];
        if slot.last != Some(params) {
            queue.write_buffer(&slot.uniform, 0, bytemuck::bytes_of(&params));
            slot.last = Some(params);
        }
        encoder.clear_buffer(&landed.depths, 0, None);
        let bound = |binding, resource| BindGroupEntry { binding, resource };
        let group = |layout: BindGroupLayout, entries: &[BindGroupEntry<'_>]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("frame generation"),
                layout: &layout,
                entries,
            })
        };
        let params = bound(0, slot.uniform.as_entire_binding());
        let depth = bound(1, BindingResource::TextureView(i.depth));
        let motion = bound(2, BindingResource::TextureView(i.motion));
        let depths = bound(3, landed.depths.as_entire_binding());
        let motions = bound(4, landed.motions.as_entire_binding());
        let groups = [
            group(
                self.land.get_bind_group_layout(0),
                &[
                    params.clone(),
                    depth.clone(),
                    motion.clone(),
                    depths.clone(),
                ],
            ),
            group(
                self.claim.get_bind_group_layout(0),
                &[
                    params.clone(),
                    depth,
                    motion.clone(),
                    depths.clone(),
                    motions.clone(),
                ],
            ),
        ];
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("frame generation"),
                timestamp_writes: None,
            });
            for (pipeline, group) in [&self.land, &self.claim].into_iter().zip(&groups) {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                let [x, y] = i.render.map(|v| v.div_ceil(8));
                pass.dispatch_workgroups(x, y, 1);
            }
        }
        let group = group(
            draw.get_bind_group_layout(0),
            &[
                params,
                motion,
                depths,
                motions,
                bound(5, BindingResource::TextureView(i.color)),
                bound(6, BindingResource::Sampler(&self.sampler)),
            ],
        );
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("frame generation"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: out,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(draw);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        Ok(None)
    }
}
