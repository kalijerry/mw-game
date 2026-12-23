//! 奇观 2：`wonder_windcarved_arch`（风蚀贸易拱门驿站）。
//!
//! 巨型天然风蚀砂岩拱门（跨度 `42`、`H = 30`），内侧多层木栈台悬廊、
//! 大块橙/红垂幔与拱腹货灯，两侧墩体凿出旅人石窟（床/熔炉/箱/桌椅）。

use super::{WonderOutput, WonderParams};
use crate::grammar::arch_curve_y;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

pub(super) fn build(
    site: &PlannedSite,
    params: WonderParams,
    _height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut WonderOutput,
) {
    let m = &palette.wonders;
    let [ax, ay, az] = site.anchor;
    let map = |u: i64, dy: i64, v: i64| -> [i64; 3] {
        if params.along_z {
            [ax + v, ay + dy, az + u]
        } else {
            [ax + u, ay + dy, az + v]
        }
    };

    // 1. 两侧厚重砂岩拱墩（u ∈ [-21..-13] ∪ [13..21]，v ∈ [-5..5]，dy = -4..=22）
    for side in [-1i64, 1] {
        let u_lo = if side < 0 { -21 } else { 13 };
        let u_hi = if side < 0 { -13 } else { 21 };
        for dy in -4..=22i64 {
            let taper = if dy >= 14 { (dy - 14) / 4 } else { 0 };
            let v_lim = (5 - taper).max(3);
            for u in u_lo..=u_hi {
                for v in -v_lim..=v_lim {
                    let blk = if dy <= 0 || (dy % 5 == 0 && v.abs() == v_lim) {
                        m.cobble
                    } else {
                        m.sandstone
                    };
                    out.set(Pass::Shell, map(u, dy, v), blk, false);
                }
            }
        }
    }

    // 2. 巨型抛物砂岩拱冠（跨度 42：u ∈ -21..=21，拱腹起自 dy=16，拱顶最高 dy=30）
    for u in -21..=21i64 {
        let s = (u + 21).clamp(0, 42);
        let soffit = 12 + arch_curve_y(s, 42, 12);
        let crown = (24 + arch_curve_y(s, 42, 6)).min(30);
        for dy in soffit..=crown {
            let thick = if u.abs() > 14 { 4 } else { 3 };
            for v in -thick..=thick {
                let blk = if dy == crown && u.abs() % 3 == 0 {
                    m.stone
                } else {
                    m.sandstone
                };
                out.set(Pass::Shell, map(u, dy, v), blk, false);
            }
        }
        // 拱腹中央悬灯
        if u.abs() <= 10 && u.rem_euclid(5) == 0 {
            out.set(
                Pass::Fixtures,
                map(u, soffit - 1, 0),
                m.lantern_hanging,
                true,
            );
        }
    }

    // 3. 两侧墩体旅人石窟（床、熔炉、箱、桌、椅、门洞净空）
    for side in [-1i64, 1] {
        let uc = side * 17;
        for dy in 1..=5i64 {
            for u in uc - 2..=uc + 2 {
                for v in -2..=2 {
                    out.set(Pass::Excavate, map(u, dy, v), m.air, true);
                }
            }
        }
        // 地板与朝向拱心的门洞
        for u in uc - 2..=uc + 2 {
            for v in -2..=2 {
                out.set(Pass::Foundation, map(u, 0, v), m.planks, true);
            }
        }
        let door_u = side * 14;
        for dy in 1..=3 {
            for v in -1..=1 {
                for step in 0..=2 {
                    out.set(
                        Pass::Excavate,
                        map(door_u - side * step, dy, v),
                        m.air,
                        true,
                    );
                }
            }
        }
        // 旅人设施
        let chest_pos = map(uc + side, 1, -2);
        out.set(Pass::Fixtures, chest_pos, m.chest, true);
        out.ensure_chest_clear(chest_pos, m.air);
        out.set(Pass::Fixtures, map(uc - side, 1, -2), m.bed, true);
        out.set(Pass::Fixtures, map(uc + side, 1, 2), m.furnace, true);
        out.fires.push(map(uc + side, 1, 2));
        out.set(Pass::Fixtures, map(uc, 1, 1), m.table, true);
        out.set(Pass::Fixtures, map(uc - side, 1, 1), m.chair, true);
        out.set(Pass::Fixtures, map(uc, 4, 0), m.lantern_hanging, true);
    }

    // 4. 内侧多层木栈台悬廊与梯道（dy = 9 与 dy = 16）
    for level in [9i64, 16] {
        let u_span = if level == 9 { 12 } else { 10 };
        for u in -u_span..=u_span {
            for v in -2..=2 {
                out.set(Pass::Foundation, map(u, level, v), m.planks, true);
                for cy in 1..=3 {
                    out.set(Pass::Excavate, map(u, level + cy, v), m.air, true);
                }
                if v.abs() == 2 && u.rem_euclid(2) == 0 {
                    out.set(Pass::Shell, map(u, level + 1, v), m.fence, true);
                }
            }
        }
    }
    // 两侧悬廊连接梯道
    for side in [-1i64, 1] {
        let lu = side * 12;
        for dy in 1..=16 {
            out.set(Pass::Excavate, map(lu, dy, 0), m.air, true);
            out.set(Pass::Fixtures, map(lu + side, dy, 0), m.ladder, true);
        }
    }
    // 上层商队货箱
    let cargo = map(0, 10, 0);
    out.set(Pass::Fixtures, cargo, m.chest, true);
    out.ensure_chest_clear(cargo, m.air);

    // 5. 大块橙/红垂幔旗帜（两侧悬垂，强化数百格剪影辨识度）
    for (u_off, cloth) in [
        (-8i64, m.cloth_orange),
        (-4, m.cloth_red),
        (4, m.cloth_red),
        (8, m.cloth_orange),
    ] {
        let s = (u_off + 21).clamp(0, 42);
        let top_dy = 12 + arch_curve_y(s, 42, 12) - 1;
        for v in [-4i64, 4] {
            for drop in 0..=6i64 {
                out.set(Pass::Fixtures, map(u_off, top_dy - drop, v), cloth, true);
            }
        }
    }
}
