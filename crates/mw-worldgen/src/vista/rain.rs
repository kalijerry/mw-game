//! 雨谷的地形：近处草坡、谷底长湖、对岸三排山。

use super::land::{bumps, grass, peaks, ramp};
use super::{Column, Ground, VISTA_SEA as SEA};
use crate::lattice::Layer;

/// 雨谷近处的草坡：镜头站在小丘上，前面先低下去，再缓缓抬到左前方的坡顶，坡面朝着镜头；
/// 过了坡顶和右边都落进谷里。每级只差一格。
pub(super) fn slope(u: i64, v: i64) -> i64 {
    // 按十六分之一格相加，最后一起取整：几段坡度叠在一处也不会一下跳两格。
    const FINE: i64 = 16;
    let near = ramp(v, 5, 22, 102 * FINE, 98 * FINE);
    let rise = ramp(v, 20, 62, 0, 4 * FINE + (-u).clamp(0, 40) * FINE / 10);
    let fall = ramp(v + u * 3 / 4, 48, 150, 0, 38 * FINE) + (u - 6).max(0) * FINE / 5
        // 右前方很快陷下去，让出谷底近处的湖。
        + (u - 14).max(0) * FINE / 2;
    let soft = Layer::new(0x97E, 24, FINE).sample(0x7A11, u, v) * v.clamp(0, 20) / 20;
    let valley = (66 + bumps(24, 60, 6, u, v)) * FINE;
    // 坡面上坑坑洼洼，等高线弯来弯去、时断时续，不是一级级修齐的梯田。
    let rough = Layer::new(0x981, 9, FINE * 3 / 4).sample(0x7A11, u, v)
        + Layer::new(0x982, 4, FINE / 3).sample(0x7A11, u, v);
    let rough = rough * (v - 4).clamp(0, 10) / 10;
    ((near + rise - fall).max(valley) + soft + rough).div_euclid(FINE)
}

/// 谷底的湖：左右长、前后窄，岸线弯弯曲曲，两岸都有林子夹着。
fn lake(u: i64, v: i64) -> bool {
    let (du, dv) = ((u - 105) / 3, v - 92 + bumps(26, 40, 6, u, 0));
    du * du + dv * dv < 26 * 26
}

pub(super) fn column(u: i64, v: i64) -> Column {
    if lake(u, v) {
        return grass(SEA - 5);
    }
    let land = slope(u, v);
    // 对岸三排山，一排比一排高，林子还看得出一棵棵。
    let far = peaks(u, v, 185, (58, 26), 58, 25)
        .max(peaks(u, v, 262, (66, 36), 74, 23))
        .max(peaks(u, v, 345, (80, 46), 96, 24));
    let mut c = grass(land.max(far));
    // 朝镜头的坎上断断续续露出泥土；右边背着镜头的坡只见得到台面，湿泥会映成灰板，不露土。
    let step = u < 0 && v < 90 && land > slope(u, v - 1).min(slope(u + 1, v));
    if step && bumps(27, 7, 6, u, v) > -2 {
        c.ground = Ground::Soil;
    }
    c
}
