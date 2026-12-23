//! 形状文法复合构件：螺旋/直跑楼梯与 5 类屋顶样式。

use crate::grammar::ring;
use crate::ir::Piece;
use crate::palette::MatToken;

/// 屋顶样式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoofStyle {
    /// 双坡人字屋顶。
    Pitched,
    /// 四坡攒尖屋顶。
    Hip,
    /// 阶梯式整数圆顶。
    Dome,
    /// 平顶垛口。
    Battlement,
    /// 断裂残顶（保留轮廓但按坐标散列制造自然缺口）。
    Fractured,
}

/// 生成闭合 4-连通方形环路径（用于连续可攀爬螺旋楼梯，相邻步高 `<= 1`）。
pub fn perimeter_ring_xz(radius: i16) -> Vec<[i16; 2]> {
    let r = radius.max(1);
    let mut ring = Vec::with_capacity((8 * r) as usize);
    for x in -r..r {
        ring.push([x, -r]);
    }
    for z in -r..r {
        ring.push([r, z]);
    }
    for x in (-r + 1..=r).rev() {
        ring.push([x, r]);
    }
    for z in (-r + 1..=r).rev() {
        ring.push([-r, z]);
    }
    ring
}

/// 生成螺旋楼梯局部坐标点列表（任意相邻高度 `Δy <= 1`，无需飞行即可登顶）。
pub fn spiral_stair_cells(
    center: [i16; 3],
    inner_r: u8,
    outer_r: u8,
    y0: i16,
    y1: i16,
) -> Vec<[i16; 3]> {
    let (lo, hi) = (y0.min(y1), y0.max(y1));
    let r_out = i16::from(outer_r.max(inner_r.max(1)));
    let track = perimeter_ring_xz(r_out);
    (lo..=hi)
        .enumerate()
        .map(|(idx, y)| {
            let [dx, dz] = track[idx % track.len()];
            [
                center[0].saturating_add(dx),
                y,
                center[2].saturating_add(dz),
            ]
        })
        .collect()
}

/// 生成直跑楼梯局部坐标点列表（纯整数插值，相邻步高 `<= 1`）。
pub fn straight_stair_cells(from: [i16; 3], to: [i16; 3], width: u8) -> Vec<[i16; 3]> {
    let dx = i64::from(to[0]) - i64::from(from[0]);
    let dy = i64::from(to[1]) - i64::from(from[1]);
    let dz = i64::from(to[2]) - i64::from(from[2]);
    let steps = dx.abs().max(dz.abs()).max(dy.abs()).max(1);
    let w = i16::from(width.max(1));
    let mut out = Vec::new();
    for i in 0..=steps {
        let x = i64::from(from[0]) + (dx * i) / steps;
        let y = i64::from(from[1]) + (dy * i) / steps;
        let z = i64::from(from[2]) + (dz * i) / steps;
        for o in 0..w {
            if dx.abs() >= dz.abs() {
                out.push([x as i16, y as i16, (z as i16).saturating_add(o)]);
            } else {
                out.push([(x as i16).saturating_add(o), y as i16, z as i16]);
            }
        }
    }
    out
}

/// 构造螺旋楼梯（当 `inner_r == 0` 时自动添加实心中心柱）。
pub fn spiral_stair(
    center: [i16; 3],
    inner_r: u8,
    outer_r: u8,
    y0: i16,
    y1: i16,
    core: MatToken,
    step: MatToken,
) -> Vec<Piece> {
    let (lo, hi) = (y0.min(y1), y0.max(y1));
    let mut out = Vec::new();
    if inner_r == 0 {
        out.push(Piece::Cuboid {
            min: [center[0], lo, center[2]],
            max: [center[0], hi, center[2]],
            token: core,
            flags: 0,
        });
    }
    out.push(Piece::Stair {
        from: [center[0], lo, center[2]],
        to: [center[0], hi, center[2]],
        width: outer_r.max(1),
        spiral: true,
        token: step,
    });
    out
}

/// 构造 5 类屋顶原语。
pub fn roof(
    min_xz: [i16; 2],
    max_xz: [i16; 2],
    base_y: i16,
    style: RoofStyle,
    token: MatToken,
    trim: MatToken,
    seed_hash: u64,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let (w, d) = (max_xz[0] - min_xz[0], max_xz[1] - min_xz[1]);
    match style {
        RoofStyle::Pitched | RoofStyle::Fractured => {
            let (mut cmin, mut cmax, mut y) = (min_xz, max_xz, base_y);
            let along_x = w >= d;
            while cmin[0] <= cmax[0] && cmin[1] <= cmax[1] {
                let end_x = if style == RoofStyle::Fractured
                    && y > base_y
                    && ((seed_hash ^ u64::from(y as u16)) & 3 == 0)
                {
                    cmin[0].saturating_add(cmax[0]).div_euclid(2)
                } else {
                    cmax[0]
                };
                out.push(Piece::Cuboid {
                    min: [cmin[0], y, cmin[1]],
                    max: [end_x, y, cmax[1]],
                    token,
                    flags: 0,
                });
                if along_x {
                    if cmin[1] == cmax[1] {
                        break;
                    }
                    cmin[1] += 1;
                    cmax[1] -= 1;
                } else {
                    if cmin[0] == cmax[0] {
                        break;
                    }
                    cmin[0] += 1;
                    cmax[0] -= 1;
                }
                y = y.saturating_add(1);
            }
        }
        RoofStyle::Hip => {
            let (mut cmin, mut cmax, mut y) = (min_xz, max_xz, base_y);
            while cmin[0] <= cmax[0] && cmin[1] <= cmax[1] {
                out.push(Piece::Cuboid {
                    min: [cmin[0], y, cmin[1]],
                    max: [cmax[0], y, cmax[1]],
                    token,
                    flags: 0,
                });
                if cmin[0] == cmax[0] && cmin[1] == cmax[1] {
                    break;
                }
                if cmin[0] < cmax[0] {
                    cmin[0] += 1;
                    cmax[0] -= 1;
                }
                if cmin[1] < cmax[1] {
                    cmin[1] += 1;
                    cmax[1] -= 1;
                }
                y = y.saturating_add(1);
            }
        }
        RoofStyle::Dome => {
            let cx = min_xz[0].saturating_add(max_xz[0]).div_euclid(2);
            let cz = min_xz[1].saturating_add(max_xz[1]).div_euclid(2);
            let r0 = (w.min(d) / 2).max(1) as u8;
            for step in 0..=r0 {
                out.push(ring(
                    [cx, base_y.saturating_add(i16::from(step)), cz],
                    r0 - step,
                    1,
                    2,
                    token,
                ));
            }
        }
        RoofStyle::Battlement => {
            out.push(Piece::Cuboid {
                min: [min_xz[0], base_y, min_xz[1]],
                max: [max_xz[0], base_y, max_xz[1]],
                token,
                flags: 0,
            });
            let y = base_y.saturating_add(1);
            for x in min_xz[0]..=max_xz[0] {
                if (x - min_xz[0]).rem_euclid(2) == 0 {
                    for z in [min_xz[1], max_xz[1]] {
                        out.push(Piece::Cuboid {
                            min: [x, y, z],
                            max: [x, y, z],
                            token: trim,
                            flags: 0,
                        });
                    }
                }
            }
            for z in (min_xz[1] + 1)..max_xz[1] {
                if (z - min_xz[1]).rem_euclid(2) == 0 {
                    for x in [min_xz[0], max_xz[0]] {
                        out.push(Piece::Cuboid {
                            min: [x, y, z],
                            max: [x, y, z],
                            token: trim,
                            flags: 0,
                        });
                    }
                }
            }
        }
    }
    out
}
