//! 材质图在显存里的纹理数组，分页和层号与颜色数组相同，只有最高档建。
use super::clear::media;
use super::geometry_group::Traced;
use super::layers::{pages, PAGES};
use super::pack::ShaderPack;
use super::surface::{mips, Surface, SurfaceMips};
use super::textures::{array_view, page, TileArray, TileSet};
use crate::grid::VoxelGrid;
use wgpu::*;
mod bind;

/// 一次算好并上传多少层。
const BATCH: usize = 128;

/// 建数组要用的数据：有材质图的层还记着颜色图的透明度，其余只有几个数。
struct SurfaceStore {
    size: u32,
    per_page: usize,
    layers: Vec<(Surface, Vec<u8>)>,
    /// 各种介质的系数，按编号排。
    media: [[f32; 4]; media::MOST + 1],
}

/// 最高档的贴图绑定组。第一次用到时才上传材质，之后留着，来回换档不用重传。
pub(super) struct Surfaces {
    store: SurfaceStore,
    tiles: TileArray,
    group: Option<BindGroup>,
}

impl Surfaces {
    pub fn new(set: &TileSet, tiles: TileArray, per_page: usize) -> Self {
        Self {
            store: SurfaceStore::new(set, per_page),
            tiles,
            group: None,
        }
    }

    /// 还没上传时上传。显存不够时返回原因，什么都不留。
    fn load(
        &mut self,
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        movers: &Buffer,
    ) -> Result<(), String> {
        if self.group.is_some() {
            return Ok(());
        }
        // 先确认纹理都建成了，再花时间算像素。
        let textures = guarded(device, || [(); 2].map(|()| self.store.textures(device)))?;
        let store = &self.store;
        let made = guarded(device, || {
            store.bind(device, queue, layout, (&self.tiles, movers), textures)
        })?;
        self.group = Some(made);
        Ok(())
    }

    /// 倒影步进要绑的网格缓冲和颜色数组。
    pub fn traced(&self, grid: &VoxelGrid, movers: &Buffer) -> Traced {
        Traced::new(grid, &self.tiles, movers)
    }

    /// 各种介质的系数，按编号排。
    pub fn media(&self) -> [[f32; 4]; media::MOST + 1] {
        self.store.media
    }

    pub fn group(&self) -> Option<&BindGroup> {
        self.group.as_ref()
    }

    /// 供粒子等通道直接采样方块颜色纹理数组。
    pub(super) fn tiles(&self) -> &TileArray {
        &self.tiles
    }
}

/// 复用根模块的统一错误捕获作用域，覆盖校验、后端内部编译与显存不足。
pub(crate) use crate::guarded;

impl super::VoxelRenderer {
    /// `pack` 要读材质图时，确保已经上传。
    pub(super) fn load_surfaces(
        &mut self,
        device: &Device,
        pack: &ShaderPack,
    ) -> Result<(), String> {
        if !pack.caps().deferred {
            return Ok(());
        }
        mw_trace::zone!("load.surfaces");
        let layout = &self.layouts.surfaced;
        let movers = self.movers.buffer();
        self.surfaces.load(device, &self.queue, layout, movers)
    }
}

/// 每种数组两页的绑定号。
const COLOR: [u32; PAGES] = [0, 4];
const MATERIAL: [u32; PAGES] = [2, 5];
const DETAIL: [u32; PAGES] = [3, 6];

fn array_entry(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

/// 只有颜色时的绑定布局：两页颜色和采样器。
pub(super) fn tile_entries() -> Vec<BindGroupLayoutEntry> {
    let mut entries = COLOR.map(array_entry).to_vec();
    entries.push(BindGroupLayoutEntry {
        binding: 1,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Sampler(SamplerBindingType::Filtering),
        count: None,
    });
    entries.push(BindGroupLayoutEntry {
        binding: 14,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Sampler(SamplerBindingType::Filtering),
        count: None,
    });
    entries
}

/// 最高档的绑定布局：再加两页材质、两页细节和倒影里会动的模型。
pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let mut entries = tile_entries();
    entries.extend(MATERIAL.into_iter().chain(DETAIL).map(array_entry));
    entries.push(super::movers::entry());
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("tiles with surfaces"),
        entries: &entries,
    })
}

fn bound(bindings: [u32; PAGES], views: &[TextureView; PAGES]) -> [BindGroupEntry<'_>; PAGES] {
    [0, 1].map(|k| BindGroupEntry {
        binding: bindings[k],
        resource: BindingResource::TextureView(&views[k]),
    })
}

impl TileArray {
    /// 对应 [`tile_entries`]。
    pub(super) fn entries(&self) -> Vec<BindGroupEntry<'_>> {
        let mut entries = bound(COLOR, &self.views).to_vec();
        entries.push(BindGroupEntry {
            binding: 1,
            resource: BindingResource::Sampler(&self.sampler),
        });
        entries.push(BindGroupEntry {
            binding: 14,
            resource: BindingResource::Sampler(&self.smooth),
        });
        entries
    }
}

impl SurfaceStore {
    fn new(set: &TileSet, per_page: usize) -> Self {
        let plain = Surface::default();
        let mut layers: Vec<_> = set
            .layers
            .iter()
            .enumerate()
            .map(|(i, pixels)| {
                let surface = set.surfaces.get(i).unwrap_or(&plain).clone();
                let cover = if surface.map.is_empty() {
                    Vec::new()
                } else {
                    pixels.iter().skip(3).step_by(4).copied().collect()
                };
                (surface, cover)
            })
            .collect();
        Self {
            media: media::number(layers.iter_mut().map(|(surface, _)| surface)),
            size: set.size,
            per_page,
            layers,
        }
    }
}
