//! 打光通道第 1 组的绑定：几何贴图、深度、间接受光，倒影步进要读的体素网格与贴图，和倒影里会动的模型。
use super::deferred::reflection_depth;
use super::layers::PAGES;
use super::textures::{array_view, page, TileArray};
use crate::grid::VoxelGrid;
use wgpu::*;

/// 深度和间接受光的绑定编号，排在各层之后。
const DEPTH_BINDING: u32 = super::deferred::LAYERS.len() as u32;
const INDIRECT_BINDING: u32 = DEPTH_BINDING + 1;
/// 步进参数、槽位、格子、材质，然后是三页颜色、采样器、会动的模型和图集。
const TRACED_BINDING: u32 = INDIRECT_BINDING + 1;
/// `grid_tiles` 三页绑定号：第 3 页排在 `atlas`（15）之后，避免与 `movers`（13）冲突。
const GRID_TILES: [u32; PAGES] = [10, 11, 16];
const GRID_SAMPLER: u32 = 12;
const GRID_ATLAS: u32 = 14;
/// 不步进时绑的空缓冲有多大：放得下每种数组的一项。
const EMPTY: u64 = 64;

pub(super) fn layout(device: &Device, reflection_depth: bool, paths: bool) -> BindGroupLayout {
    let entry = |binding, sample_type| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type,
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let plain = TextureSampleType::Float { filterable: false };
    let mut entries: Vec<_> = (0..DEPTH_BINDING).map(|i| entry(i, plain)).collect();
    entries.push(entry(DEPTH_BINDING, TextureSampleType::Depth));
    entries.push(entry(INDIRECT_BINDING, plain));
    let traced = |i, ty| BindGroupLayoutEntry {
        binding: TRACED_BINDING + i,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let buffer = |ty| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let color = BindingType::Texture {
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension: TextureViewDimension::D2Array,
        multisampled: false,
    };
    entries.push(traced(0, buffer(BufferBindingType::Uniform)));
    let read = BufferBindingType::Storage { read_only: true };
    entries.extend((1..4).map(|i| traced(i, buffer(read))));
    entries.extend(GRID_TILES.map(|binding| traced(binding - TRACED_BINDING, color)));
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    entries.push(traced(GRID_SAMPLER - TRACED_BINDING, sampler));
    entries.push(super::movers::entry());
    entries.push(traced(GRID_ATLAS - TRACED_BINDING, color));
    if reflection_depth {
        entries.push(entry(reflection_depth::BINDING, plain));
    }
    if paths {
        use super::path_lighting::{CACHE_BINDING, FRAME_BINDING};
        entries.extend(
            [
                (
                    CACHE_BINDING,
                    BufferBindingType::Storage { read_only: false },
                ),
                (FRAME_BINDING, BufferBindingType::Uniform),
            ]
            .map(|(binding, ty)| BindGroupLayoutEntry {
                binding,
                visibility: ShaderStages::FRAGMENT,
                ty: buffer(ty),
                count: None,
            }),
        );
    }
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("geometry layers"),
        entries: &entries,
    })
}

/// 没有间接光通道时绑的 1×1 全零贴图。
fn no_indirect(device: &Device) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("no indirect light"),
            size: Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// 倒影步进要绑的东西。
pub(super) struct Traced {
    /// 参数、槽位、格子、材质。
    buffers: [Buffer; 4],
    pages: [TextureView; PAGES],
    sampler: Sampler,
    movers: Buffer,
    atlas: TextureView,
}

impl Traced {
    pub fn new(grid: &VoxelGrid, tiles: &TileArray, movers: &Buffer) -> Self {
        let buffers = [grid.tracing(), grid.slots(), grid.cells(), grid.materials()];
        Self {
            buffers: buffers.map(Buffer::clone),
            pages: tiles.views.clone(),
            sampler: tiles.sampler.clone(),
            movers: movers.clone(),
            atlas: tiles.atlas.view.clone(),
        }
    }

    /// 没有网格时的空绑定：步数为 0。
    fn nothing(device: &Device) -> Self {
        let empty = device.create_buffer(&BufferDescriptor {
            label: Some("no voxel grid"),
            size: EMPTY,
            usage: BufferUsages::UNIFORM | BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let blank = array_view(&page(device, "no tiles", 1, 0));
        Self {
            buffers: [(); 4].map(|()| empty.clone()),
            pages: [(); PAGES].map(|()| blank.clone()),
            atlas: blank.clone(),
            sampler: device.create_sampler(&SamplerDescriptor::default()),
            movers: empty,
        }
    }
}

/// `views` 依次是各层和深度。没有间接受光或网格的传 `None`。
pub(super) fn group(
    device: &Device,
    layout: &BindGroupLayout,
    views: &[TextureView],
    indirect: Option<&TextureView>,
    traced: Option<&Traced>,
    reflection_depth: Option<&TextureView>,
    paths: Option<[&Buffer; 2]>,
) -> BindGroup {
    let dark = indirect.is_none().then(|| no_indirect(device));
    let nothing = traced.is_none().then(|| Traced::nothing(device));
    let mut entries: Vec<_> = (0..)
        .zip(views.iter().chain(indirect.or(dark.as_ref())))
        .map(|(binding, view)| BindGroupEntry {
            binding,
            resource: BindingResource::TextureView(view),
        })
        .collect();
    if let Some(view) = reflection_depth {
        entries.push(BindGroupEntry {
            binding: reflection_depth::BINDING,
            resource: BindingResource::TextureView(view),
        });
    }
    if let Some(t) = traced.or(nothing.as_ref()) {
        for (i, buf) in t.buffers.iter().enumerate() {
            entries.push(BindGroupEntry {
                binding: TRACED_BINDING + i as u32,
                resource: buf.as_entire_binding(),
            });
        }
        for (binding, view) in GRID_TILES.into_iter().zip(&t.pages) {
            entries.push(BindGroupEntry {
                binding,
                resource: BindingResource::TextureView(view),
            });
        }
        entries.push(BindGroupEntry {
            binding: GRID_SAMPLER,
            resource: BindingResource::Sampler(&t.sampler),
        });
        entries.push(BindGroupEntry {
            binding: super::movers::BINDING,
            resource: t.movers.as_entire_binding(),
        });
        entries.push(BindGroupEntry {
            binding: GRID_ATLAS,
            resource: BindingResource::TextureView(&t.atlas),
        });
    }
    if let Some(paths) = paths {
        use super::path_lighting::{CACHE_BINDING, FRAME_BINDING};
        entries.extend([CACHE_BINDING, FRAME_BINDING].into_iter().zip(paths).map(
            |(binding, buffer)| BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            },
        ));
    }
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("geometry layers"),
        layout,
        entries: &entries,
    })
}

impl super::VoxelRenderer {
    /// 几何贴图的绑定组，带上这一帧的间接受光贴图和体素网格；都没有时用建好的那一份。
    pub(super) fn read_geometry(
        &self,
        device: &Device,
        indirect: Option<&TextureView>,
        grid: Option<&VoxelGrid>,
    ) -> Option<BindGroup> {
        let geometry = self.geometry.as_ref()?;
        (indirect.is_some() || grid.is_some()).then(|| {
            let traced = grid.map(|g| self.surfaces.traced(g, self.movers.buffer()));
            group(
                device,
                &self.layouts.geometry,
                &geometry.views,
                indirect,
                traced.as_ref(),
                geometry.reflection_depth_view(&self.layouts),
                None,
            )
        })
    }
}
