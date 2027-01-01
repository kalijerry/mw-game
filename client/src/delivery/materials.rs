//! CPU 材质输入。保留原贴图和槽位顺序，后端自行生成各级采样数据。
use crate::voxel::glow::{Glow, Inside, Soaks};
use serde::{Deserialize, Serialize};

const MAX_EMISSION: f32 = 64.;

/// 一个贴图槽位的材质。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Surface {
    /// 与颜色图同尺寸的材质图，原样的四个通道；没有时为空。
    #[serde(with = "super::codec::bytes")]
    pub map: Vec<u8>,
    /// 切线空间法线，透明像素回退到高度梯度。
    #[serde(with = "super::codec::bytes")]
    pub normals: Vec<u8>,
    /// 材质分组，见 materials::channels。
    pub family: u8,
    /// 画上去的一个像素占这张图几个像素（小贴图放大后大于 1）。
    pub texel: u32,
    /// 原图画的是连续的起伏，不是一格一格的像素画，见 `FINE_ART`。
    pub fine: bool,
    /// 这张图横跨几格，叶簇是 2。
    pub blocks: u32,
    /// 透光比例，255 为全透。
    pub translucency: u8,
    /// 发光倍数，见 [`pack_emission`]。
    pub emission: u8,
    /// 雨水渗下去的方式。
    pub soaks: Soaks,
    /// 半透明方块里面的介质。
    pub inside: Option<Inside>,
    /// 颜色图是一整块手画贴图，放进图集而不是三页贴图层，见 `voxel/atlas.rs`。
    pub atlas: bool,
}

impl Surface {
    /// 与透明体着色器使用同一份散射标记。
    pub fn needs_ice(&self) -> bool {
        self.inside.is_some_and(|i| i.cloudy != 0)
    }

    pub fn new(map: Option<Vec<u8>>, texel: u32, blocks: u32, glow: Glow) -> Self {
        let map = map.unwrap_or_default();
        let glows = map.chunks_exact(4).any(|p| p[2] > 0);
        Self {
            // 没有材质图时这几项不起作用，统一成一个值，免得相同的图被分成两层。
            texel: if map.is_empty() { 0 } else { texel.max(1) },
            blocks: if map.is_empty() { 0 } else { blocks.max(1) },
            fine: false,
            // 发光倍数只乘在发光的像素上。
            emission: if glows {
                pack_emission(glow.emission)
            } else {
                0
            },
            translucency: (glow.translucency.clamp(0., 1.) * 255.).round() as u8,
            soaks: glow.soaks,
            inside: glow.inside,
            atlas: false,
            normals: Vec::new(),
            family: 0,
            map,
        }
    }
}

/// 发光倍数最大 64，屏幕只有 0.35：开方后存，暗的也有足够精度。着色器里平方再乘 64。
pub fn pack_emission(strength: f32) -> u8 {
    ((strength.clamp(0., MAX_EMISSION) / MAX_EMISSION).sqrt() * 255.).round() as u8
}

/// CPU-side layers. All layers share one square size.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileSet {
    pub size: u32,
    #[serde(with = "super::codec::layers")]
    pub layers: Vec<Vec<u8>>,
    /// 与 `layers` 同序的材质；比它短时，缺的按没有材质图处理。
    pub surfaces: Vec<Surface>,
}

impl TileSet {
    /// Layers are sRGB-encoded bytes, sampled without conversion.
    /// Flat-colour placeholder layers so the renderer works before art exists.
    pub fn placeholder(count: usize) -> Self {
        let size = 16;
        let layers = (0..count)
            .map(|i| {
                let h = (i as u32).wrapping_mul(2654435761);
                let base = [
                    90 + ((h >> 8) & 0x7f) as u8,
                    90 + ((h >> 16) & 0x7f) as u8,
                    90 + ((h >> 24) & 0x7f) as u8,
                ];
                (0..size * size)
                    .flat_map(|p: u32| {
                        let n = ((p.wrapping_mul(40503) >> 3) & 7) as u8;
                        [
                            base[0].saturating_add(n),
                            base[1].saturating_add(n),
                            base[2].saturating_add(n),
                            255,
                        ]
                    })
                    .collect()
            })
            .collect();
        Self {
            size,
            layers,
            surfaces: vec![],
        }
    }

    pub fn is_valid(&self) -> bool {
        let whole = |i: usize| self.surfaces.get(i).is_some_and(|s| s.atlas);
        let square = |l: &[u8]| {
            let side = (l.len() / 4).isqrt();
            side.is_power_of_two() && side * side * 4 == l.len()
        };
        let Some(expected) = (self.size as usize)
            .checked_pow(2)
            .and_then(|n| n.checked_mul(4))
        else {
            return false;
        };
        expected != 0
            && !self.layers.is_empty()
            && self
                .layers
                .iter()
                .enumerate()
                .all(|(i, l)| l.len() == expected || (whole(i) && square(l)))
    }
}
