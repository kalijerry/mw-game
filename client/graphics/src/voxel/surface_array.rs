//! 材质图在显存里的纹理数组，分页和层号与颜色数组相同，只有最高档建。
use super::clear::media;
use super::geometry_group::Traced;
use super::layers::{pages, ATLAS, PAGE, PAGES};
use super::pack::ShaderPack;
use super::surface::{mips, Surface, SurfaceMips};
use super::textures::{array_view, page, TileArray, TileSet};
use crate::grid::VoxelGrid;
use wgpu::*;
mod bind;
use super::materials::table::{self, Table};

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

/// 介质编号分配完再按显卡实际页长建表。顶点里的各页仍按 PAGE 间隔排号。
pub(super) struct IceLayers([Vec<bool>; PAGES]);

impl IceLayers {
    fn new(store: &SurfaceStore) -> Self {
        Self(
            pages(&store.layers, store.per_page)
                .map(|page| page.iter().map(|(s, _)| s.needs_ice()).collect()),
        )
    }

    /// 认不出的层保留完整绘制。
    pub fn contains(&self, layer: u16) -> bool {
        let layer = usize::from(layer);
        // 图集里的块没有材质。
        if (ATLAS..usize::from(u16::MAX)).contains(&layer) {
            return false;
        }
        self.0
            .get(layer / PAGE)
            .and_then(|page| page.get(layer % PAGE))
            .copied()
            .unwrap_or(true)
    }
}

/// 最高档的贴图绑定组。第一次用到时才上传材质，之后留着，来回换档不用重传。
pub(super) struct Surfaces {
    store: SurfaceStore,
    pub ice: IceLayers,
    tiles: TileArray,
    group: Option<BindGroup>,
    table: Option<Table>,
}

impl Surfaces {
    pub fn new(set: &TileSet, tiles: TileArray, per_page: usize) -> Self {
        let store = SurfaceStore::new(set, per_page);
        Self {
            ice: IceLayers::new(&store),
            store,
            tiles,
            group: None,
            table: None,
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
        let (made, table) = guarded(device, || {
            let table = Table::new(device, &store.layers, store.per_page);
            let made = store.bind(
                device,
                queue,
                layout,
                (&self.tiles, movers, &table),
                textures,
            );
            (made, table)
        })?;
        self.table = Some(table);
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

/// 每种数组三页的绑定号。
const COLOR: [u32; PAGES] = [0, 4, 7];
const MATERIAL: [u32; PAGES] = [2, 5, 8];
const DETAIL: [u32; PAGES] = [3, 6, 9];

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

/// 只有颜色时的绑定布局：三页颜色、图集和采样器。
pub(super) fn tile_entries() -> Vec<BindGroupLayoutEntry> {
    let mut entries = COLOR.map(array_entry).to_vec();
    entries.push(array_entry(super::atlas::BINDING));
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

/// 最高档的绑定布局：再加三页材质、三页细节和倒影里会动的模型。
pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let mut entries = tile_entries();
    entries.extend(MATERIAL.into_iter().chain(DETAIL).map(array_entry));
    entries.push(super::movers::entry());
    entries.push(table::entry());
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("tiles with surfaces"),
        entries: &entries,
    })
}

fn bound(bindings: [u32; PAGES], views: &[TextureView; PAGES]) -> [BindGroupEntry<'_>; PAGES] {
    std::array::from_fn(|k| BindGroupEntry {
        binding: bindings[k],
        resource: BindingResource::TextureView(&views[k]),
    })
}

impl TileArray {
    /// 对应 [`tile_entries`]。
    pub(super) fn entries(&self) -> Vec<BindGroupEntry<'_>> {
        let mut entries = bound(COLOR, &self.views).to_vec();
        entries.push(BindGroupEntry {
            binding: super::atlas::BINDING,
            resource: BindingResource::TextureView(&self.atlas.view),
        });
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

#[cfg(test)]
mod tests {
    use super::{IceLayers, Surface, SurfaceStore, TileSet};
    use crate::voxel::{layers, water::Liquids};
    use mw_scene::voxel::glow::{Inside, Soaks};
    use mw_scene::voxel::vertex::{flags, ChunkVertex};
    use mw_scene::voxel::MeshPart;

    #[test]
    fn ice_follows_the_packed_material_across_pages_and_replacements() {
        let mut set = TileSet::placeholder(4);
        set.surfaces = vec![Surface::default(); 4];
        let glass = Inside {
            tint: [255, 80, 80],
            cloudy: 0,
        };
        set.surfaces[1].inside = Some(glass);
        set.surfaces[2].inside = Some(Inside { cloudy: 1, ..glass });
        // 透光和渗水位组合后也会进入着色器的冰分支。
        set.surfaces[3].soaks = Soaks::Turf;
        set.surfaces[3].translucency = 128;
        let layers = layers::dedupe(&set, 4).table.paged(2);
        let ice = IceLayers::new(&SurfaceStore::new(&set, 2));
        assert!(!ice.contains(layers.layer(0)));
        assert!(!ice.contains(layers.layer(1)));
        assert!(ice.contains(layers.layer(2)));
        assert!(ice.contains(layers.layer(3)));
        assert!(ice.contains(2) && ice.contains(u16::MAX));

        let mut part = MeshPart::default();
        let mut liquids = Liquids::default();
        liquids.know(&[2], &layers);
        let vertex = |tile, flags| ChunkVertex {
            tile,
            flags,
            pos: [0.; 3],
            normal: 2,
            u: 0,
            v: 0,
            block_light: 0,
            sky_light: 0,
            ao: 0,
        };
        part.vertices.extend([vertex(1, 0), vertex(2, 0)]);
        let wet_glass = liquids.sort(&part, &layers, &ice);
        assert!(wet_glass.clear && wet_glass.wet && wet_glass.glass && !wet_glass.ice);
        part.vertices.push(vertex(2, flags::EMISSIVE));
        let mixed = liquids.sort(&part, &layers, &ice);
        assert!(mixed.ice && wet_glass.or(mixed).ice);

        set.surfaces[2].inside = Some(glass);
        let swapped = IceLayers::new(&SurfaceStore::new(&set, 2));
        assert!(!liquids.sort(&part, &layers, &swapped).ice);
    }
}
