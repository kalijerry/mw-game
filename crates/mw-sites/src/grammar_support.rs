//! 形状文法支撑与桥梁力学构件：`extrude_y`、悬臂牛腿、飞扶壁与跨水桥墩规划。

use crate::grammar::{flare_rect, roof, RoofStyle};
use crate::ir::Piece;
use crate::palette::MatToken;
use crate::plan::Dir4;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 单个桥墩的规划结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgePier {
    /// 桥墩水平坐标 `(x, z)`。
    pub xz: [i64; 2],
    /// 桥墩顶面高度（接桥面底部）。
    pub top_y: i64,
    /// 桥墩底面高度（触达实心基床或 `bed_y - 1`）。
    pub bottom_y: i64,
    /// 该桥墩是否位于水域（`surface < SEA_LEVEL`）。
    pub in_water: bool,
}

/// 桥梁力学规划结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgePlan {
    /// 桥面有效高度（通航水域自动抬高以留足 1–2 格拱腹净空）。
    pub deck_y: i64,
    /// 通航净空顶面高度（若跨越通航水域，为 `SEA_LEVEL + 2`）。
    pub clearance_y: Option<i64>,
    /// 沿线桥墩列表（含两端桥台）。
    pub piers: Vec<BridgePier>,
}

/// 垂直堆叠楼层并在层间插入腰线，可选顶层垛口。
#[allow(clippy::too_many_arguments)]
pub fn extrude_y(
    min_xz: [i16; 2],
    max_xz: [i16; 2],
    base_y: i16,
    floor_h: i16,
    floors: u8,
    wall: MatToken,
    belt: MatToken,
    battlement: bool,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let h = floor_h.max(2);
    let mut y = base_y;
    for f in 0..floors.max(1) {
        let top = y.saturating_add(h - 1);
        out.push(Piece::HollowBox {
            min: [min_xz[0], y, min_xz[1]],
            max: [max_xz[0], top, max_xz[1]],
            wall,
            air: true,
        });
        if f + 1 < floors {
            let (bmin, bmax) = flare_rect(min_xz, max_xz, 1, 1);
            out.push(Piece::Cuboid {
                min: [bmin[0], top, bmin[1]],
                max: [bmax[0], top, bmax[1]],
                token: belt,
                flags: 0,
            });
        }
        y = top.saturating_add(1);
    }
    if battlement {
        out.extend(roof(
            min_xz,
            max_xz,
            y,
            RoofStyle::Battlement,
            belt,
            belt,
            0,
        ));
    }
    out
}

/// 悬臂平台：自动在底面逐级补齐牛腿托架，保证零无支撑外挑块。
pub fn cantilever(
    base_min: [i16; 3],
    base_max: [i16; 3],
    dir: Dir4,
    overhang: u8,
    corbel_steps: u8,
    deck: MatToken,
    corbel: MatToken,
) -> Vec<Piece> {
    let ov = i16::from(overhang.max(1));
    let steps = i16::from(corbel_steps.max(1));
    let deck_y = base_max[1];
    let slab = |dist: i16, y: i16| -> ([i16; 3], [i16; 3]) {
        match dir {
            Dir4::North => (
                [base_min[0], y, base_min[2].saturating_sub(dist)],
                [base_max[0], y, base_min[2].saturating_sub(1)],
            ),
            Dir4::South => (
                [base_min[0], y, base_max[2].saturating_add(1)],
                [base_max[0], y, base_max[2].saturating_add(dist)],
            ),
            Dir4::West => (
                [base_min[0].saturating_sub(dist), y, base_min[2]],
                [base_min[0].saturating_sub(1), y, base_max[2]],
            ),
            Dir4::East => (
                [base_max[0].saturating_add(1), y, base_min[2]],
                [base_max[0].saturating_add(dist), y, base_max[2]],
            ),
        }
    };
    let (dmin, dmax) = slab(ov, deck_y);
    let mut out = vec![Piece::Cuboid {
        min: dmin,
        max: dmax,
        token: deck,
        flags: 0,
    }];
    for r in 1..=steps {
        let num = i64::from(ov) * i64::from(steps - r + 1) + i64::from(steps) - 1;
        let reach = (num / i64::from(steps)).clamp(1, i64::from(ov)) as i16;
        let (cmin, cmax) = slab(reach, deck_y.saturating_sub(r));
        out.push(Piece::Cuboid {
            min: cmin,
            max: cmax,
            token: corbel,
            flags: 0,
        });
    }
    out
}

/// 生成斜收飞扶壁或角护柱。
pub fn buttress(
    min: [i16; 3],
    max: [i16; 3],
    corners: bool,
    depth: u8,
    taper: u8,
    token: MatToken,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let (d0, tp) = (i16::from(depth.max(1)), i16::from(taper.max(1)));
    let anchors = if corners {
        [
            [min[0], min[2]],
            [max[0], min[2]],
            [min[0], max[2]],
            [max[0], max[2]],
        ]
    } else {
        let mx = min[0].saturating_add(max[0]).div_euclid(2);
        let mz = min[2].saturating_add(max[2]).div_euclid(2);
        [[mx, min[2]], [mx, max[2]], [min[0], mz], [max[0], mz]]
    };
    let total_h = (max[1] - min[1]).max(1);
    let layers = (d0 / tp).max(1);
    for l in 0..layers {
        let reach = (d0 - l * tp).max(1);
        let y0 = min[1].saturating_add((total_h * l) / layers);
        let y1 = min[1]
            .saturating_add(((total_h * (l + 1)) / layers).max(l + 1))
            .min(max[1]);
        for [ax, az] in anchors {
            let ox = if ax == min[0] {
                -reach
            } else if ax == max[0] {
                reach
            } else {
                0
            };
            let oz = if az == min[2] {
                -reach
            } else if az == max[2] {
                reach
            } else {
                0
            };
            out.push(Piece::Cuboid {
                min: [
                    ax.min(ax.saturating_add(ox)),
                    y0,
                    az.min(az.saturating_add(oz)),
                ],
                max: [
                    ax.max(ax.saturating_add(ox)),
                    y1,
                    az.max(az.saturating_add(oz)),
                ],
                token,
                flags: 0,
            });
        }
    }
    out
}

/// 逐列采样地表规划桥梁：按 `pier_spacing ∈ [4, 6]` 自动下落桥墩至实心基床，
/// 通航水域自动抬高拱腹净空 1–2 格以供船只通行。
pub fn bridge_piers(
    start: [i64; 2],
    end: [i64; 2],
    deck_y: i64,
    pier_spacing: i64,
    navigable_water: bool,
    height: &dyn HeightSource,
    seed: i64,
) -> BridgePlan {
    let spacing = pier_spacing.clamp(4, 6);
    let (dx, dz) = (end[0] - start[0], end[1] - start[1]);
    let steps = dx.abs().max(dz.abs()).max(1);
    let mut has_water = false;
    let mut samples = Vec::with_capacity((steps + 1) as usize);
    for i in 0..=steps {
        let x = start[0] + (dx * i) / steps;
        let z = start[1] + (dz * i) / steps;
        let surf = height.surface(seed, x, z);
        if surf < SEA_LEVEL {
            has_water = true;
        }
        samples.push(([x, z], surf));
    }
    let clearance_y = (navigable_water && has_water).then_some(SEA_LEVEL + 2);
    let effective_deck = clearance_y.map_or(deck_y, |c| deck_y.max(c + 1));
    let mut piers = Vec::new();
    for (i, &(xz, surf)) in samples.iter().enumerate() {
        if i == 0 || i == samples.len() - 1 || (i as i64) % spacing == 0 {
            piers.push(BridgePier {
                xz,
                top_y: effective_deck - 1,
                bottom_y: (surf - 1).max(1),
                in_water: surf < SEA_LEVEL,
            });
        }
    }
    BridgePlan {
        deck_y: effective_deck,
        clearance_y,
        piers,
    }
}
