//! 贴图槽位到纹理数组层的映射：图像和材质都相同的槽位共用一层。
//!
//! 网格里带的是槽位号，上传顶点时按表换成层号。一个纹理数组装不下时接着放第二页，层号从
//! [`PAGE`] 起算，着色器按层号选页。两页都满时，多出来的图像
//! 画成缺失贴图（第 0 层），让玩家仍能进世界。

use super::surface::Surface;
use super::textures::TileSet;
use mw_scene::voxel::vertex::{ChunkVertex, VERTEX_BYTES};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// 第二页的第一个层号，也是一页最多的层数，与着色器里的 `PAGE` 相同。
pub const PAGE: usize = 2048;
/// 每种贴图有几页。
pub const PAGES: usize = 2;

/// 按页切开；`per_page` 是显卡一个纹理数组能装的层数。
pub(super) fn pages<T>(layers: &[T], per_page: usize) -> [&[T]; PAGES] {
    let (first, second) = layers.split_at(per_page.min(layers.len()));
    [first, second]
}

/// 一套贴图去重后的结果。
pub struct Layers {
    /// 只含互不相同的图像，第 0 层仍是缺失贴图。
    pub set: TileSet,
    /// 下标是槽位号，值是层号。
    pub table: LayerTable,
    /// 因层数不够而画成缺失贴图的不同图像数。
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

    /// 第 `per_page` 层起挪到第二页的层号上。
    pub fn paged(mut self, per_page: usize) -> Self {
        for layer in &mut self.0 {
            if usize::from(*layer) >= per_page {
                *layer = (usize::from(*layer) - per_page + PAGE) as u16;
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

/// 去重以后要上传几层。只数不复制，估显存用。
pub fn distinct(set: &TileSet) -> usize {
    let plain = Surface::default();
    contents(set, &plain)
        .into_iter()
        .collect::<HashSet<_>>()
        .len()
}

/// 合并颜色和材质都相同的层，保持首次出现的顺序，最多保留 `limit` 层。
pub fn dedupe(set: &TileSet, limit: usize) -> Layers {
    let mut seen: HashMap<Content, Option<u16>> = HashMap::new();
    let (mut layers, mut surfaces) = (Vec::new(), Vec::new());
    let mut dropped = 0;
    let limit = limit.min(usize::from(u16::MAX));
    let plain = Surface::default();
    let table = contents(set, &plain)
        .into_iter()
        .map(|content| {
            let (pixels, surface) = (content.pixels, content.surface);
            let layer = *seen.entry(content).or_insert_with(|| {
                if layers.len() < limit {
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
        dropped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(values: &[u8]) -> TileSet {
        TileSet {
            size: 1,
            layers: values.iter().map(|&v| vec![v; 4]).collect(),
            surfaces: vec![],
        }
    }

    #[test]
    fn direct_and_buffered_packing_preserve_order_and_remap_only_tiles() {
        let layers = LayerTable(vec![0, 1, 2, 1]).paged(2);
        let a = ChunkVertex {
            pos: [-3.25, 0.125, 17.],
            normal: 3,
            u: 241,
            v: 5,
            tile: 2,
            block_light: 19,
            sky_light: 227,
            ao: 2,
            flags: 7,
        };
        let b = ChunkVertex {
            tile: 3,
            block_light: 64,
            ..a
        };
        let c = ChunkVertex {
            tile: u16::MAX,
            pos: [1., 2., 3.],
            ..a
        };
        let order = [c, a, b, a];
        let second = ChunkVertex {
            tile: PAGE as u16,
            ..a
        };
        let expected = [
            ChunkVertex { tile: 0, ..c },
            second,
            ChunkVertex { tile: 1, ..b },
            second,
        ]
        .map(|v| v.to_bytes());
        assert_eq!(
            layers.pack(order.iter()).as_slice(),
            expected.as_flattened()
        );

        let mut bytes = [0xab; 4 * VERTEX_BYTES + 8];
        let end = 4 + 4 * VERTEX_BYTES;
        layers.pack_into(order.iter(), wgpu::WriteOnly::from_mut(&mut bytes[4..end]));
        layers.pack_into(
            std::iter::empty(),
            wgpu::WriteOnly::from_mut(&mut bytes[..0]),
        );
        assert_eq!(&bytes[4..end], expected.as_flattened());
        assert_eq!(bytes[..4], [0xab; 4]);
        assert_eq!(bytes[end..], [0xab; 4]);
    }

    #[test]
    fn identical_images_share_a_layer() {
        let got = dedupe(&set(&[0, 7, 9, 7, 0]), 2048);
        assert_eq!(got.set.layers, set(&[0, 7, 9]).layers);
        let layers: Vec<u16> = (0..6).map(|s| got.table.layer(s)).collect();
        assert_eq!(layers, [0, 1, 2, 1, 0, 0]);
        assert_eq!(got.dropped, 0);
    }

    #[test]
    fn overflowing_images_fall_back_to_the_missing_layer() {
        let got = dedupe(&set(&[0, 1, 2, 3, 1, 3]), 3);
        assert_eq!(got.set.layers.len(), 3);
        let layers: Vec<u16> = (0..6).map(|s| got.table.layer(s)).collect();
        assert_eq!(layers, [0, 1, 2, 0, 1, 0]);
        assert_eq!(got.dropped, 1);
    }

    #[test]
    fn the_same_colours_with_another_surface_get_their_own_layer() {
        let mut two = set(&[5, 5, 5]);
        let shiny = Surface {
            map: vec![255; 4],
            ..Surface::default()
        };
        two.surfaces = vec![Surface::default(), shiny.clone()];
        let got = dedupe(&two, 2048);
        let layers: Vec<u16> = (0..3).map(|s| got.table.layer(s)).collect();
        assert_eq!(layers, [0, 1, 0]);
        assert_eq!(got.set.surfaces, [Surface::default(), shiny]);
    }
}
