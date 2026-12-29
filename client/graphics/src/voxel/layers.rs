//! 贴图槽位到纹理数组层的映射：图像和材质都相同的槽位共用一层。
//!
//! 网格里带的是槽位号，上传顶点时按表换成层号。一个纹理数组装不下时依次放到后续页，每页层号从
//! `page * `[`PAGE`] 起算，着色器按层号选页。所有页都满时，多出来的图像
//! 画成缺失贴图（第 0 层），让玩家仍能进世界。

use super::surface::Surface;
use super::textures::TileSet;
use mw_scene::voxel::vertex::{ChunkVertex, VERTEX_BYTES};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// 相邻两页层号的间距，也是一页最多的层数，与着色器里的 `PAGE` 相同。
pub const PAGE: usize = 2048;
/// 每种贴图有几页。
pub const PAGES: usize = 3;
/// 整张贴图（手画机器）的块从这个号起，不占上面各页的层，见 [`super::atlas`]。与着色器里的 `ATLAS` 相同。
pub const ATLAS: usize = PAGE * PAGES;

/// 按页切开；`per_page` 是显卡一个纹理数组能装的层数。
pub(super) fn pages<T>(layers: &[T], per_page: usize) -> [&[T]; PAGES] {
    let mut rest = layers;
    std::array::from_fn(|_| {
        let (head, tail) = rest.split_at(per_page.min(rest.len()));
        rest = tail;
        head
    })
}

/// 一套贴图去重后的结果。
pub struct Layers {
    /// 只含互不相同的图像，第 0 层仍是缺失贴图。
    pub set: TileSet,
    /// 下标是槽位号，值是层号。
    pub table: LayerTable,
    /// 整张贴图的块，编号 [`ATLAS`]` + 下标`。
    pub atlas: Vec<Vec<u8>>,
    /// 因层数或编号不够而画成缺失贴图的不同图像数。
    pub dropped: usize,
}

/// 槽位号到层号的表。
#[derive(Clone, Debug, Default)]
pub struct LayerTable(Vec<u16>);

impl LayerTable {
    /// 槽位对应的层；表外的槽位显示缺失贴图。
    pub fn layer(&self, slot: u16) -> u16 {
        self.0.get(usize::from(slot)).copied().unwrap_or(0)
    }

    /// 按显卡单页上限 `per_page` 把层号换算到各页（每页从 `page * PAGE` 起算）。
    pub fn paged(mut self, per_page: usize) -> Self {
        let cap = per_page.saturating_mul(PAGES).min(ATLAS);
        for layer in &mut self.0 {
            let idx = usize::from(*layer);
            if idx < ATLAS {
                *layer = if idx < cap {
                    ((idx / per_page) * PAGE + idx % per_page) as u16
                } else {
                    0
                };
            }
        }
        self
    }

    fn vertex_bytes(&self, mut v: ChunkVertex) -> [u8; VERTEX_BYTES] {
        v.tile = self.layer(v.tile);
        v.to_bytes()
    }

    /// 按上传字节布局打包顶点，贴图字段换成层号。
    pub fn pack<'a>(&self, vertices: impl ExactSizeIterator<Item = &'a ChunkVertex>) -> Vec<u8> {
        let mut out = Vec::with_capacity(vertices.len() * VERTEX_BYTES);
        for &v in vertices {
            out.extend_from_slice(&self.vertex_bytes(v));
        }
        out
    }

    /// 按同一布局逐顶点填满只写的上传暂存区。
    pub(super) fn pack_into<'a>(
        &self,
        vertices: impl ExactSizeIterator<Item = &'a ChunkVertex>,
        target: wgpu::WriteOnly<'_, [u8]>,
    ) {
        let (slots, rest) = target.into_chunks::<VERTEX_BYTES>();
        debug_assert!(rest.is_empty());
        slots.write_iter(vertices.map(|&v| self.vertex_bytes(v)));
    }
}

/// 一个槽位的内容，按内容比较。哈希只喂预先分头算好的指纹：
/// 高精度贴图有上 GB，整份过默认哈希要好几秒。
struct Content<'a> {
    print: u64,
    pixels: &'a [u8],
    surface: &'a Surface,
}

impl PartialEq for Content<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.print == other.print && self.pixels == other.pixels && self.surface == other.surface
    }
}

impl Eq for Content<'_> {}

impl Hash for Content<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.print);
    }
}

/// 颜色图和材质图的指纹。相同内容一定相同；撞了由逐字节比较分开。
fn fingerprint(parts: [&[u8]; 2]) -> u64 {
    const ODD: u64 = 0x9E37_79B9_7F4A_7C15;
    let mix = |h: u64, v: u64| (h.rotate_left(5) ^ v).wrapping_mul(ODD);
    parts.into_iter().fold(0, |h, bytes| {
        let words = bytes.chunks_exact(8);
        let rest = words.remainder().iter();
        let h = words.fold(mix(h, bytes.len() as u64), |h, w| {
            mix(h, u64::from_le_bytes(w.try_into().expect("8 字节")))
        });
        rest.fold(h, |h, &b| mix(h, u64::from(b)))
    })
}

fn contents<'a>(set: &'a TileSet, plain: &'a Surface) -> Vec<Content<'a>> {
    let slots: Vec<usize> = (0..set.layers.len()).collect();
    super::par::map(&slots, |&slot| {
        let pixels = set.layers[slot].as_slice();
        let surface = set.surfaces.get(slot).unwrap_or(plain);
        Content {
            print: fingerprint([pixels, &surface.map]),
            pixels,
            surface,
        }
    })
}

/// 去重以后各页里要上传几层，整张贴图的块不算（它自己按显存降档）。只数不复制，估显存用。
pub fn distinct(set: &TileSet) -> usize {
    let plain = Surface::default();
    contents(set, &plain)
        .into_iter()
        .filter(|content| !content.surface.atlas)
        .collect::<HashSet<_>>()
        .len()
}

/// 合并颜色和材质都相同的层，保持首次出现的顺序，最多保留 `limit` 层。
pub fn dedupe(set: &TileSet, limit: usize) -> Layers {
    let mut seen: HashMap<Content, Option<u16>> = HashMap::new();
    let (mut layers, mut surfaces, mut atlas) = (Vec::new(), Vec::new(), Vec::new());
    let mut dropped = 0;
    let limit = limit.min(ATLAS);
    let most_blocks = usize::from(u16::MAX) - ATLAS;
    let plain = Surface::default();
    let table = contents(set, &plain)
        .into_iter()
        .map(|content| {
            let (pixels, surface) = (content.pixels, content.surface);
            let layer = *seen.entry(content).or_insert_with(|| {
                if surface.atlas && atlas.len() < most_blocks {
                    atlas.push(pixels.to_vec());
                    Some((ATLAS + atlas.len() - 1) as u16)
                } else if !surface.atlas && layers.len() < limit {
                    layers.push(pixels.to_vec());
                    surfaces.push(surface.clone());
                    Some((layers.len() - 1) as u16)
                } else {
                    dropped += 1;
                    None
                }
            });
            layer.unwrap_or(0)
        })
        .collect();
    Layers {
        set: TileSet {
            size: set.size,
            layers,
            surfaces,
        },
        table: LayerTable(table),
        atlas,
        dropped,
    }
}

#[cfg(test)]
mod tests;
