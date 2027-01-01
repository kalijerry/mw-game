//! 每盏局部灯的方向缓存，硬件查询只在独立计算通道里运行。
use bytemuck::{Pod, Zeroable};
use wgpu::*;

const SIZE: u32 = 32;
const LIGHTS: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct Lights {
    lamps: [[f32; 4]; LIGHTS],
    ids: [u32; LIGHTS],
}

impl Lights {
    pub(crate) fn new(lights: impl Iterator<Item = (u32, [f32; 4])>) -> Self {
        let mut packed = Self::default();
        for (slot, (id, at)) in lights.take(LIGHTS).enumerate() {
            packed.lamps[slot] = at;
            packed.ids[slot] = id;
        }
        packed
    }

    pub(super) fn count(self) -> u32 {
        self.ids.iter().take_while(|&&id| id != 0).count() as u32
    }

    pub(crate) fn is_empty(self) -> bool {
        self.ids[0] == 0
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.ids
            .iter()
            .zip(self.lamps)
            .take_while(|(id, _)| **id != 0)
            .map(|(_, lamp)| lamp)
    }
}

#[derive(Clone)]
pub(crate) struct Layout {
    pub(crate) sample: BindGroupLayout,
    storage: BindGroupLayout,
    compute: ComputePipeline,
}

impl Layout {
    pub(crate) fn new(device: &Device, scene: &BindGroupLayout) -> Self {
        let create = |stage, ty| {
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("lamp direction cache"),
                entries: &[
                    BindGroupLayoutEntry {
                        binding: 0,
                        visibility: stage,
                        ty: BindingType::Buffer {
                            ty: BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    BindGroupLayoutEntry {
                        binding: 1,
                        visibility: stage,
                        ty,
                        count: None,
                    },
                ],
            })
        };
        let sample = create(
            ShaderStages::FRAGMENT,
            BindingType::Texture {
                sample_type: TextureSampleType::Uint,
                view_dimension: TextureViewDimension::D2Array,
                multisampled: false,
            },
        );
        let storage = create(
            ShaderStages::COMPUTE,
            BindingType::StorageTexture {
                access: StorageTextureAccess::WriteOnly,
                format: TextureFormat::R32Uint,
                view_dimension: TextureViewDimension::D2Array,
            },
        );
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("bake lamp directions"),
            bind_group_layouts: &[Some(scene), Some(&storage)],
            immediate_size: 0,
        });
        let src = concat!(
            "enable wgpu_ray_query;\n",
            include_str!("cube_mapping.wgsl"),
            include_str!("cube_bake.wgsl"),
        );
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("bake lamp directions"),
            source: ShaderSource::Wgsl(src.into()),
        });
        let compute = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("bake lamp directions"),
            layout: Some(&layout),
            module: &shader,
            entry_point: Some("bake"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            sample,
            storage,
            compute,
        }
    }
}

pub(crate) struct Cache {
    pub(crate) sample: BindGroup,
    bake: [Bake; LIGHTS],
    lamps: Buffer,
    sample_lights: Lights,
    anchors: [Option<[f32; 4]>; LIGHTS],
    stale: [bool; LIGHTS],
    cursor: usize,
}

struct Bake {
    group: BindGroup,
    lamps: Buffer,
}

impl Cache {
    pub(crate) fn new(device: &Device, layout: &Layout) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("lamp direction cache"),
            dimension: TextureDimension::D2,
            size: Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 6 * LIGHTS as u32,
            },
            format: TextureFormat::R32Uint,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
            mip_level_count: 1,
            sample_count: 1,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let uniform = || {
            device.create_buffer(&BufferDescriptor {
                label: Some("cached lamp positions and slots"),
                size: size_of::<Lights>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let bind = |layout, lamps: &Buffer, view: &TextureView| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("lamp direction cache"),
                layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: lamps.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(view),
                    },
                ],
            })
        };
        let lamps = uniform();
        let bake = std::array::from_fn(|slot| {
            let view = texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                base_array_layer: slot as u32 * 6,
                array_layer_count: Some(6),
                ..Default::default()
            });
            let lamps = uniform();
            Bake {
                group: bind(&layout.storage, &lamps, &view),
                lamps,
            }
        });
        Self {
            sample: bind(&layout.sample, &lamps, &view),
            bake,
            lamps,
            sample_lights: Lights::default(),
            anchors: [None; LIGHTS],
            stale: [false; LIGHTS],
            cursor: 0,
        }
    }

    pub(crate) fn update(
        &mut self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        layout: &Layout,
        scene: &BindGroup,
        lights: Lights,
        scene_changed: bool,
    ) -> bool {
        if scene_changed {
            self.stale.fill(true);
        }
        let desired = self.arrange(lights);
        let next = (0..LIGHTS).map(|i| (self.cursor + i) % LIGHTS).find(|&i| {
            desired.ids[i] != 0 && (self.stale[i] || !within(self.anchors[i], desired.lamps[i], 1.))
        });
        if let Some(i) = next {
            let lamp = desired.lamps[i];
            let gpu = &self.bake[i];
            let args = Lights::new(std::iter::once((desired.ids[i], lamp)));
            queue.write_buffer(&gpu.lamps, 0, bytemuck::bytes_of(&args));
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("lamp direction cache"),
                ..Default::default()
            });
            pass.set_pipeline(&layout.compute);
            pass.set_bind_group(0, scene, &[]);
            pass.set_bind_group(1, &gpu.group, &[]);
            pass.dispatch_workgroups(SIZE.div_ceil(8), SIZE.div_ceil(8), 6);
            self.anchors[i] = Some(lamp);
            self.stale[i] = false;
            self.cursor = (i + 1) % LIGHTS;
        }
        let mut sample = Lights::default();
        for i in 0..LIGHTS {
            if desired.ids[i] != 0 && within(self.anchors[i], desired.lamps[i], 2.) {
                sample.ids[i] = desired.ids[i];
                sample.lamps[i] = self.anchors[i].unwrap();
            }
        }
        if sample != self.sample_lights {
            queue.write_buffer(&self.lamps, 0, bytemuck::bytes_of(&sample));
            self.sample_lights = sample;
        }
        next.is_some()
    }

    fn arrange(&self, lights: Lights) -> Lights {
        let mut desired = Lights::default();
        let mut used = [false; LIGHTS];
        for (source, &lamp) in lights.lamps[..lights.count() as usize].iter().enumerate() {
            if let Some(slot) =
                (0..LIGHTS).find(|&i| desired.ids[i] == 0 && self.anchors[i] == Some(lamp))
            {
                desired.ids[slot] = lights.ids[source];
                desired.lamps[slot] = lamp;
                used[source] = true;
            }
        }
        for (source, &id) in lights.ids.iter().enumerate() {
            if id == 0 || used[source] {
                continue;
            }
            let place = |i: usize| desired.ids[i] == 0;
            let slot = (0..LIGHTS)
                .find(|&i| place(i) && self.sample_lights.ids[i] == id)
                .or_else(|| (0..LIGHTS).find(|&i| place(i)))
                .unwrap();
            desired.ids[slot] = id;
            desired.lamps[slot] = lights.lamps[source];
        }
        desired
    }
}

// 按方向图一格在灯范围边缘的宽度限制复用。旧图只给当前射线提供候选。
fn within(anchor: Option<[f32; 4]>, lamp: [f32; 4], texels: f32) -> bool {
    anchor.is_some_and(|a| {
        let reach = texels * lamp[3] / SIZE as f32;
        let distance: f32 = (0..3).map(|i| (a[i] - lamp[i]).powi(2)).sum();
        a[3] == lamp[3] && distance <= reach * reach
    })
}
