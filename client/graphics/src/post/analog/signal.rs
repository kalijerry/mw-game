//! 一个显示空间通道。只有拖尾需要按列归约，只有隔行或掉帧才保留第二张图。
use super::{TapeSettings, SOURCE};
use crate::{pipeline::Output, targets};
use wgpu::*;

struct Field {
    view: TextureView,
    scan: Option<BindGroup>,
    show: BindGroup,
}

pub(super) struct Signal {
    scan: Option<ComputePipeline>,
    show: RenderPipeline,
    fields: Vec<Field>,
    index: usize,
    params: Buffer,
}

impl Signal {
    pub fn fits(&self, size: [u32; 2], format: TextureFormat, history: bool, smear: bool) -> bool {
        let t = self.input().texture();
        [t.width(), t.height()] == size
            && t.format() == format
            && self.fields.len() == 1 + usize::from(history)
            && self.scan.is_some() == smear
    }

    pub fn input(&self) -> &TextureView {
        &self.fields[self.index].view
    }

    pub fn new(
        device: &Device,
        size: [u32; 2],
        format: TextureFormat,
        history: bool,
        smear: bool,
        previous: Option<&Self>,
    ) -> Self {
        let label = Some("tape");
        // 拖动窗口或切换隔行时只换纹理和绑定，沿用同格式的管线。
        let module = std::cell::LazyCell::new(|| {
            device.create_shader_module(ShaderModuleDescriptor {
                label,
                source: ShaderSource::Wgsl(SOURCE.into()),
            })
        });
        let scan = smear.then(|| {
            if let Some(old) = previous.and_then(|p| p.scan.as_ref()) {
                return old.clone();
            }
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label,
                layout: None,
                module: &module,
                entry_point: Some("vertical"),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        let show = match previous {
            Some(p) if p.input().texture().format() == format => p.show.clone(),
            _ => device.create_render_pipeline(&RenderPipelineDescriptor {
                label,
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("play"),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            }),
        };
        let buffer = |size, usage| {
            device.create_buffer(&BufferDescriptor {
                label,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let params = buffer(80, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let columns = buffer(
            if smear { u64::from(size[0]) * 16 } else { 16 },
            BufferUsages::STORAGE,
        );
        let make = || {
            targets::texture(
                device,
                "tape field",
                size,
                Output { format, samples: 1 },
                TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default())
        };
        let first = make();
        let second = history.then(make);
        let bind = |now: &TextureView, previous: &TextureView| {
            let group = |layout: BindGroupLayout, entries: &[BindGroupEntry<'_>]| {
                device.create_bind_group(&BindGroupDescriptor {
                    label,
                    layout: &layout,
                    entries,
                })
            };
            let entry = |binding, resource| BindGroupEntry { binding, resource };
            let input = || entry(0, BindingResource::TextureView(now));
            let scan = scan.as_ref().map(|p| {
                group(
                    p.get_bind_group_layout(0),
                    &[input(), entry(4, columns.as_entire_binding())],
                )
            });
            let show = group(
                show.get_bind_group_layout(0),
                &[
                    input(),
                    entry(1, BindingResource::TextureView(previous)),
                    entry(2, params.as_entire_binding()),
                    entry(3, columns.as_entire_binding()),
                ],
            );
            Field {
                view: now.clone(),
                scan,
                show,
            }
        };
        let mut fields = vec![bind(&first, second.as_ref().unwrap_or(&first))];
        if let Some(ref other) = second {
            fields.push(bind(other, &first));
        }
        Self {
            scan,
            show,
            fields,
            index: 0,
            params,
        }
    }

    pub fn draw(
        &mut self,
        q: &Queue,
        encoder: &mut CommandEncoder,
        out: &TextureView,
        s: TapeSettings,
        clock: [f32; 3],
    ) {
        let field = &self.fields[self.index];
        let f = |v: u8| f32::from(v.min(100)) * 0.01;
        let uniform = [
            f(s.gain),
            f(s.smear),
            f(s.shot),
            f(s.dark),
            f(s.blotches),
            f(s.columns),
            f(s.defects),
            f32::from(s.chroma.min(2)),
            f(s.bleed),
            f(s.blocks),
            f(s.ringing),
            f(s.interlace),
            clock[0],
            clock[1],
            clock[2],
            f32::from(u8::from(out.texture().format().is_srgb())),
            f32::from(u8::from(s.sensor_noise())),
            0.,
            0.,
            0.,
        ];
        q.write_buffer(&self.params, 0, bytemuck::cast_slice(&uniform));
        if let (Some(pipe), Some(group)) = (&self.scan, &field.scan) {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("tape columns"),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(out.texture().width().div_ceil(32), 1, 1);
        }
        crate::post::fill(
            encoder,
            &self.show,
            &field.show,
            out,
            LoadOp::Clear(Color::BLACK),
        );
        if self.fields.len() == 2 {
            self.index ^= 1;
        }
    }
}
