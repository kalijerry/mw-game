//! 材质图：把资源包的 `<贴图名>_m.png` 变成着色器直接能用的两层数据。
//!
//! 一层是材质（粗糙度、金属、发光、高度），一层是细节（法线、透光、缝隙遮蔽）。法线和
//! 缝隙遮蔽都从高度算，一个画上去的像素一个值，保住像素块面。远处的层级（mip）平均的是
//! 法线本身，平均后变短的部分折成更大的粗糙度，凹凸缩小后高光变宽而不是变闪。

use mw_scene::voxel::glow::{Glow, Inside, Soaks};
mod length_ops;
use length_ops::detail;
use length_ops::halve;
use length_ops::kind;
use length_ops::length;
use length_ops::material;
use length_ops::thin_and_level;

/// 高度图从 0 到 255 对应的深度（格）。
pub const DEPTH: f32 = 0.14;
/// 发光倍数的上限，与资源包格式一致。
const MAX_EMISSION: f32 = 64.;
/// 没有材质图时的光滑度。
const PLAIN_SMOOTHNESS: f32 = 0.1;

/// 原图一格方块画这么多像素起，算连续的起伏：缩小了用也不按像素走台阶。
pub const FINE_ART: u32 = 128;
/// 记在像素级别里：连续的起伏，级别是 0。
const FINE_LEVEL: u32 = 6;

/// 一个贴图槽位的材质。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Surface {
    /// 与颜色图同尺寸的材质图，原样的四个通道；没有时为空。
    pub map: Vec<u8>,
    /// 切线空间法线，透明像素回退到高度梯度。
    pub normals: Vec<u8>,
    /// 材质分组，见 materials::channels。
    pub family: u8,
    /// 画上去的一个像素占这张图几个像素（小贴图放大后大于 1）。
    pub texel: u32,
    /// 原图画的是连续的起伏，不是一格一格的像素画，见 [`FINE_ART`]。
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
    /// 介质的编号，建材质数组时给，见 `clear/media.rs`；0 是没有。
    pub medium: u8,
    /// 颜色图是一整块手画贴图，放进图集而不是三页贴图层，见 `voxel/atlas.rs`。
    pub atlas: bool,
}

impl Surface {
    /// 与 medium_of、is_glass 一致。渗水和透光也占用这些位，按实际写入细节图的值判断。
    pub(super) fn needs_ice(&self) -> bool {
        let packed = thin_and_level(self);
        packed & 8 != 0 && packed >> 4 != 0 && packed & 15 != 15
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
            medium: 0,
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

/// 一个像素的材质，全部是线性量，可以直接求平均。
#[derive(Clone, Copy, Default)]
struct Texel {
    /// 朝外为 z；平均后短于 1。
    normal: [f32; 3],
    /// 微表面粗糙度 α 的平方。
    alpha2: f32,
    metal: f32,
    /// 亮度，0..1 对应 0..64 倍。
    emission: f32,
    height: f32,
    cavity: f32,
    /// 颜色图在这里有多不透明，平均时当权重。
    weight: f32,
}

/// 同一层号的两张图的各级像素，从大到小。
pub struct SurfaceMips {
    pub material: Vec<Vec<u8>>,
    pub detail: Vec<Vec<u8>>,
}

/// `cover` 是同一槽位颜色图的透明度，一个像素一个字节；没有材质图时不看。
pub fn mips(surface: &Surface, cover: &[u8], size: u32) -> SurfaceMips {
    let thin = thin_and_level(surface);
    if surface.map.is_empty() {
        let kind = if surface.medium == 0 {
            kind(surface.soaks)
        } else {
            0.
        };
        return plain(thin, kind, size);
    }
    let mut texels = texels(surface, cover, size);
    if surface.medium == 0 && surface.soaks != Soaks::No {
        // 渗水的面都不是金属，这一格改记它是哪一种。
        texels
            .iter_mut()
            .for_each(|t| t.metal = kind(surface.soaks));
    }
    let mut out = SurfaceMips {
        material: Vec::new(),
        detail: Vec::new(),
    };
    let mut side = size;
    loop {
        out.material
            .push(texels.iter().flat_map(material).collect());
        out.detail
            .push(texels.iter().flat_map(|t| detail(t, thin)).collect());
        if side == 1 {
            return out;
        }
        // 只在首次合并画上去的像素时估算细纹。放大的同一像素、渗水面和介质沿用原值。
        let scale = if side == size / surface.texel.max(1)
            && surface.soaks == Soaks::No
            && surface.medium == 0
        {
            DEPTH * side as f32 / surface.blocks.max(1) as f32
        } else {
            0.
        };
        texels = halve(&texels, side, scale);
        side /= 2;
    }
}

/// 没有材质图的层每级都是同一个值，直接填满。
fn plain(thin: u8, metal: f32, size: u32) -> SurfaceMips {
    let flat = Texel {
        normal: [0., 0., 1.],
        metal,
        alpha2: (1. - PLAIN_SMOOTHNESS).powi(4),
        cavity: 1.,
        ..Texel::default()
    };
    let [rough, metal, glow, _] = material(&flat);
    let fill = |pixel: [u8; 4]| {
        (0..=size.ilog2())
            .map(|level| pixel.repeat((size >> level).pow(2) as usize))
            .collect()
    };
    SurfaceMips {
        material: fill([rough, metal, glow, 0]),
        detail: fill(detail(&flat, thin)),
    }
}

fn texels(s: &Surface, cover: &[u8], size: u32) -> Vec<Texel> {
    let n = size as i32;
    let index = |x: i32, y: i32| (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize * 4;
    let step = s.texel as i32;
    // 贴图里一个画上去的像素在世界里的边长（格）。
    let width = s.texel as f32 * s.blocks as f32 / size as f32;
    let strength = f32::from(s.emission) / 255.;
    (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let here = i as usize * 4;
            let own = f32::from(s.map[here + 3]) / 255. * DEPTH;
            // 透明的邻居没有高度，当作和自己一样高。
            let height = |dx: i32, dy: i32| {
                let k = index(x + dx * step, y + dy * step);
                if cover[k / 4] < 128 {
                    own
                } else {
                    f32::from(s.map[k + 3]) / 255. * DEPTH
                }
            };
            // 法线和遮蔽共用四个正邻的高度，每个邻居只读一次。
            let (left, right) = (height(-1, 0), height(1, 0));
            let (top, bottom) = (height(0, -1), height(0, 1));
            let slope = |a: f32, b: f32| (a - b) / (2. * width);
            let normal = match s.normals.get(here..here + 4) {
                Some(p) if p[3] > 0 => {
                    let unpack = |b: u8| (f32::from(b) - 128.) / 127.;
                    unit([unpack(p[0]), unpack(p[1]), unpack(p[2]).max(0.01)])
                }
                _ => unit([slope(left, right), slope(top, bottom), 1.]),
            };
            // 周围八个像素各挡住多少天空：仰角正弦的平方。
            let blocked_by = |h: f32, away: f32| {
                let up = (h - own).max(0.);
                up * up / (up * up + away * away)
            };
            let corner = width * std::f32::consts::SQRT_2;
            let blocked = blocked_by(height(-1, -1), corner)
                + blocked_by(top, width)
                + blocked_by(height(1, -1), corner)
                + blocked_by(left, width)
                + blocked_by(right, width)
                + blocked_by(height(-1, 1), corner)
                + blocked_by(bottom, width)
                + blocked_by(height(1, 1), corner);
            let rough = 1. - f32::from(s.map[here]) / 255.;
            let glow = f32::from(s.map[here + 2]) / 255. * strength * strength;
            Texel {
                normal,
                alpha2: rough.powi(4),
                metal: f32::from(s.map[here + 1]) / 255.,
                emission: glow,
                height: f32::from(s.map[here + 3]) / 255.,
                cavity: 1. - blocked / 8.,
                weight: f32::from(cover[here / 4]) / 255.,
            }
        })
        .collect()
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let len = length(v).max(1e-6);
    v.map(|c| c / len)
}
