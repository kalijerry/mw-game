//! 低分辨率预处理、重投影、历史重建。共用一组参数和交替的历史贴图。
use super::{Frame, Inputs};
use wgpu::*;

fn layout(device: &Device, post: bool) -> BindGroupLayout {
    use BindingType::*;
    use BufferBindingType::*;
    let buffer = |ty| Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = |sample_type| Texture {
        sample_type,
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    };
    let image = texture(TextureSampleType::Float { filterable: true });
    let read = buffer(Storage { read_only: true });
    let write = if post {
        StorageTexture {
            access: StorageTextureAccess::WriteOnly,
            format: TextureFormat::Rgba16Float,
            view_dimension: TextureViewDimension::D2,
        }
    } else {
        buffer(Storage { read_only: false })
    };
    let types = [
        buffer(Uniform),
        image,
        image,
        texture(TextureSampleType::Float { filterable: false }),
        image,
        Sampler(SamplerBindingType::Filtering),
        read,
        if post {
            read
        } else {
            texture(TextureSampleType::Depth)
        },
        read,
        write,
        write,
    ];
    let entries = std::array::from_fn::<_, 11, _>(|i| BindGroupLayoutEntry {
        binding: i as u32,
        visibility: ShaderStages::COMPUTE,
        ty: types[i],
        count: None,
    });
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("sampling"),
        entries: &entries,
    })
}

pub(super) struct Passes {
    before: Vec<ComputePipeline>,
    mid: bool,
    after: ComputePipeline,
    sampler: Sampler,
    params: Buffer,
    linear: bool,
}

impl Passes {
    pub fn new(device: &Device, linear: bool, mid: bool) -> Self {
        let make = |post, source: &'static str, entries: &[&str]| {
            let name = Some(if post {
                "sampling reconstruction"
            } else {
                "sampling preparation"
            });
            let shader = device.create_shader_module(ShaderModuleDescriptor {
                label: name,
                source: ShaderSource::Wgsl(source.into()),
            });
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: name,
                bind_group_layouts: &[Some(&layout(device, post))],
                immediate_size: 0,
            });
            entries
                .iter()
                .map(|entry| {
                    device.create_compute_pipeline(&ComputePipelineDescriptor {
                        label: Some(entry),
                        layout: Some(&layout),
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: PipelineCompilationOptions {
                            constants: &[("mid", f64::from(mid))],
                            ..Default::default()
                        },
                        cache: None,
                    })
                })
                .collect::<Vec<_>>()
        };
        let kernels: &[&str] = if mid {
            &["clear_depth", "scatter_depth", "depth_mask", "main"]
        } else {
            &["clear_depth", "scatter_depth", "main"]
        };
        let before = make(
            false,
            concat!(include_str!("common.wgsl"), include_str!("pre.wgsl")),
            kernels,
        );
        let after = make(
            true,
            concat!(include_str!("common.wgsl"), include_str!("post.wgsl")),
            &["main"],
        )
        .remove(0);
        let sampler = device.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let params = device.create_buffer(&BufferDescriptor {
            label: Some("sampling params"),
            size: 32,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            before,
            after,
            sampler,
            params,
            linear,
            mid,
        }
    }

    pub fn bind(
        &self,
        device: &Device,
        queue: &Queue,
        f: &Frame,
        i: &Inputs<'_>,
    ) -> [BindGroup; 2] {
        let prev = f.slot;
        let now = 1 - prev;
        let valid = if f.valid && !i.reset { 1. } else { 0. };
        let hdr = if self.linear { 1. } else { 0. };
        let params = [
            i.jitter[0],
            i.jitter[1],
            valid,
            hdr,
            i.near,
            i.far,
            (i.fovy * 0.5).tan(),
            0.,
        ];
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        let [color, motion, exposure, depth, result] = [
            i.color,
            i.motion,
            i.exposure.unwrap_or(i.color),
            i.depth,
            i.result,
        ]
        .map(|t| t.create_view(&Default::default()));
        let view = BindingResource::TextureView;
        [false, true].map(|post| {
            let pipeline = if post { &self.after } else { &self.before[0] };
            let temporal = if post { now } else { prev };
            let last = if post {
                [
                    f.aux[now].as_entire_binding(),
                    f.kpn.buffer.as_entire_binding(),
                    view(&f.history[now]),
                    view(&result),
                ]
            } else {
                [
                    view(&depth),
                    f.aux[prev].as_entire_binding(),
                    f.aux[now].as_entire_binding(),
                    f.input.buffer.as_entire_binding(),
                ]
            };
            let shared = [
                self.params.as_entire_binding(),
                view(&color),
                view(&motion),
                view(&exposure),
                view(&f.history[prev]),
                BindingResource::Sampler(&self.sampler),
                f.temporal[temporal].buffer.as_entire_binding(),
            ];
            let entries: Vec<_> = shared
                .into_iter()
                .chain(last)
                .enumerate()
                .map(|(at, resource)| BindGroupEntry {
                    binding: at as u32,
                    resource,
                })
                .collect();
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("sampling frame"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        })
    }

    pub fn prepare(&self, encoder: &mut CommandEncoder, bindings: &BindGroup, [w, h]: [u32; 2]) {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_bind_group(0, bindings, &[]);
        for (index, pipeline) in self.before.iter().enumerate() {
            pass.set_pipeline(pipeline);
            let groups = |x: u32| {
                let r = if self.mid { x / 2 } else { x };
                (if index + 1 == self.before.len() {
                    r
                } else {
                    r / 2
                })
                .div_ceil(8)
            };
            pass.dispatch_workgroups(groups(w), groups(h), 1);
        }
    }

    pub fn reconstruct(
        &self,
        encoder: &mut CommandEncoder,
        bindings: &BindGroup,
        [w, h]: [u32; 2],
    ) {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.after);
        pass.set_bind_group(0, bindings, &[]);
        pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
    }
}
