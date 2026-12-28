//! 从 `surface` 拆出：`length`、`halve`、`kind` 等。

use super::*;

pub(super) fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|c| c * c).sum::<f32>().sqrt()
}

/// 每 2×2 个像素并成一个，透明的不算；全透明时照样平均，免得除以零。
pub(super) fn halve(src: &[Texel], size: u32, scale: f32) -> Vec<Texel> {
    let half = size / 2;
    (0..half * half)
        .map(|i| {
            let (x, y) = (i % half * 2, i / half * 2);
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(dx, dy)| src[((y + dy) * size + x + dx) as usize]);
            let total: f32 = four.iter().map(|t| t.weight).sum();
            let shares = if total > 0. && total < 4. {
                four.map(|t| t.weight / total)
            } else {
                [0.25; 4]
            };
            let mean = |get: &dyn Fn(&Texel) -> f32| {
                four.iter().zip(shares).map(|(t, w)| get(t) * w).sum()
            };
            let normal = [0, 1, 2].map(|k| mean(&|t| t.normal[k]));
            let mut alpha2: f32 = mean(&|t| t.alpha2);
            if scale > 0.
                && total == 4.
                && alpha2 < RIDGE_LIMIT
                && four.iter().all(|t| t.metal == four[0].metal)
            {
                // 只补法线平均尚未覆盖的部分，后续层沿用这份差额。
                let floor = ridge_variance(&four, scale);
                if floor > alpha2 {
                    alpha2 = alpha2.max(floor - normal_variance(normal));
                }
            }
            Texel {
                normal,
                alpha2,
                metal: mean(&|t| t.metal),
                emission: mean(&|t| t.emission),
                height: mean(&|t| t.height),
                cavity: mean(&|t| t.cavity),
                weight: total / 4.,
            }
        })
        .collect()
}

// 只补偿光滑面。限制到坡度均方根 0.1，感知粗糙度约 0.32，保留清晰的反光。
const RIDGE_LIMIT: f32 = 0.01;

/// 一像素宽的峰谷两侧同高，中心差分会把它看作平面。用高度差补回反向的坡度。
fn ridge_variance([a, b, c, d]: &[Texel; 4], scale: f32) -> f32 {
    let edge = |p: &Texel, q: &Texel, axis: usize| {
        let slope = (p.height - q.height) * scale;
        // 两倍中心坡度减去这条边的坡度，就是外侧一条边的坡度。
        // 保留法线的 z 作投影权重。两端都反号才计入，斜面和单个台阶不计。
        let turn = |n: [f32; 3]| slope * (slope * n[2] - 2. * n[axis]);
        turn(p.normal).min(turn(q.normal)).max(0.)
    };
    // 每方向两条边取均值，按法线的两像素跨度换算到坡度平方。
    let sum = edge(a, b, 0) + edge(c, d, 0) + edge(a, c, 1) + edge(b, d, 1);
    (sum / 8.).min(RIDGE_LIMIT)
}

/// 渗水的面在金属那一格里记的值，solid.wgsl 按它分辨。
pub(super) fn kind(soaks: Soaks) -> f32 {
    match soaks {
        Soaks::No | Soaks::Sand => 0.,
        Soaks::Cloth => 0.5,
        Soaks::Turf => 1.,
    }
}

pub(super) fn byte(v: f32) -> u8 {
    (v.clamp(0., 1.) * 255.).round() as u8
}

// 平均法线越短，说明底下的朝向越散，折成粗糙度。
fn normal_variance(normal: [f32; 3]) -> f32 {
    let len = length(normal).clamp(0.05, 1.);
    2. * (1. - len) / len
}

/// 粗糙度、金属、发光（开方）、高度。高度 0 留给“没有材质图”。
pub(super) fn material(t: &Texel) -> [u8; 4] {
    let alpha2 = (t.alpha2 + normal_variance(t.normal)).min(1.);
    [
        byte(alpha2.powf(0.25)),
        byte(t.metal),
        byte(t.emission.sqrt()),
        byte(t.height).max(1),
    ]
}

/// 透光留高 4 位，有介质的半透明方块改记介质编号，并把第 3 位置上；第 3 位平时记渗不渗水，低 3 位记画上去的一个像素在第几级正好是一个像素（连续的起伏记 6），
/// 不散光的介质（玻璃）固定记 7。
pub(super) fn thin_and_level(surface: &Surface) -> u8 {
    let thin = (u32::from(surface.translucency) * 15 + 127) / 255;
    let thin = if surface.medium > 0 {
        u32::from(surface.medium)
    } else {
        thin
    };
    let level = match surface.texel.max(1).trailing_zeros() {
        0 if surface.fine => FINE_LEVEL,
        level => level.min(FINE_LEVEL - 1),
    };
    let glass = surface.medium > 0 && surface.inside.is_some_and(|i| i.cloudy == 0);
    let level = if glass { 7 } else { level };
    let soaks = surface.soaks != Soaks::No || surface.medium > 0;
    (thin << 4 | u32::from(soaks) << 3 | level) as u8
}

/// 法线的 x、y（128 为零），透光与像素级别，缝隙遮蔽。
pub(super) fn detail(t: &Texel, thin: u8) -> [u8; 4] {
    let n = unit(t.normal);
    let signed = |v: f32| (v * 127. + 128.).round() as u8;
    [signed(n[0]), signed(n[1]), thin, byte(t.cavity)]
}
