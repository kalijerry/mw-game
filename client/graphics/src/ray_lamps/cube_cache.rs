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
    storage: BindGroup,
    lamps: Buffer,
    last: Option<Lights>,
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
        let lamps = device.create_buffer(&BufferDescriptor {
            label: Some("cached lamp positions and slots"),
            size: size_of::<Lights>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = |layout| {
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
                        resource: BindingResource::TextureView(&view),
                    },
                ],
            })
        };
        Self {
            sample: bind(&layout.sample),
            storage: bind(&layout.storage),
            lamps,
            last: None,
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
        if !scene_changed && self.last == Some(lights) {
            return false;
        }
        self.last = Some(lights);
        queue.write_buffer(&self.lamps, 0, bytemuck::bytes_of(&lights));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("lamp direction cache"),
            ..Default::default()
        });
        pass.set_pipeline(&layout.compute);
        pass.set_bind_group(0, scene, &[]);
        pass.set_bind_group(1, &self.storage, &[]);
        pass.dispatch_workgroups(SIZE.div_ceil(8), SIZE.div_ceil(8), 6 * lights.count());
        true
    }
}
