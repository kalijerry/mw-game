//! 奇观 1：`wonder_cavern_citadel`（洞穹嵌套地下石城）。
//!
//! 位于 `y = 14..46`、直径约 `68` 的天然溶洞内：
//! 外环弧形街廊、4 座整数抛物拱桥飞架中央「议事圆堡」、
//! 玻璃密封的熔岩暗窗与荧光蕨勾勒纵深层次，圆堡内含顶级藏宝室与安全着陆平台。

use super::WonderOutput;
use crate::grammar::arch_curve_y;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;

pub(super) fn build(
    _seed: i64,
    site: &PlannedSite,
    palette: &BlockPalette,
    out: &mut WonderOutput,
) {
    let m = &palette.wonders;
    let [ax, _, az] = site.anchor;
    let floor_y = 22i64;
    let base_y = 14i64;
    let top_y = 46i64;

    // 1. 中央「议事圆堡」（r = 8..=9，y = 14..=40）
    let keep_r = 9i64;
    for dz in -keep_r..=keep_r {
        for dx in -keep_r..=keep_r {
            let d2 = dx * dx + dz * dz;
            if d2 > keep_r * keep_r {
                continue;
            }
            let (wx, wz) = (ax + dx, az + dz);
            // 承重底座柱体直达 y=14
            if d2 <= 25 {
                out.set(Pass::Foundation, [wx, base_y, wz], m.deep_stone, false);
                if d2 == 16 || d2 == 20 {
                    for y in base_y + 1..floor_y {
                        out.set(Pass::Foundation, [wx, y, wz], m.ruin_pillar, false);
                    }
                }
            }
            // 圆堡地板（y = floor_y）
            let f_blk = if d2 <= 9 {
                m.iron_block
            } else if d2 <= 36 {
                m.ruin_floor
            } else {
                m.ruin_brick
            };
            out.set(Pass::Foundation, [wx, floor_y, wz], f_blk, true);
            // 圆堡内腔清空（y = floor_y+1..=35）
            if d2 <= 49 {
                for y in floor_y + 1..=35 {
                    out.set(Pass::Excavate, [wx, y, wz], m.air, false);
                }
            }
            // 环形堡墙与穹顶边缘
            if (50..=81).contains(&d2) {
                for y in floor_y + 1..=36 {
                    let blk = if y == 36 || (y % 4 == 0 && (dx.abs() == dz.abs())) {
                        m.ruin_pillar
                    } else if y == floor_y + 3 && (dx == 0 || dz == 0) {
                        m.air
                    } else if (y == 28 || y == 32) && (dx.abs() <= 1 || dz.abs() <= 1) {
                        m.glass
                    } else if (y == 28 || y == 32) && (dx.abs() == 6 && dz.abs() == 6) {
                        m.lava
                    } else {
                        m.ruin_brick
                    };
                    let pass = if blk == m.air {
                        Pass::Excavate
                    } else {
                        Pass::Shell
                    };
                    out.set(pass, [wx, y, wz], blk, blk == m.lava || blk == m.glass);
                }
            }
            // 圆堡锥形顶盖（y = 37..=40）
            for (tier, y) in (37..=40).enumerate() {
                let lim = keep_r - (tier as i64) * 2;
                if d2 <= lim * lim && d2 >= (lim - 2).max(0) * (lim - 2).max(0) {
                    out.set(Pass::Shell, [wx, y, wz], m.deep_stone, false);
                }
            }
        }
    }
    // 密封熔岩暗窗四向补齐玻璃壳
    for sx in [-6i64, 6] {
        for sz in [-6i64, 6] {
            for y in [28i64, 32] {
                out.set(Pass::Shell, [ax + sx, y, az + sz], m.lava, true);
                for d in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                    let p = [ax + sx + d[0], y, az + sz + d[1]];
                    out.set(Pass::Shell, p, m.glass, true);
                }
            }
        }
    }

    // 2. 四向正交门洞与拱桥（连接外环街廊 r = 22 到圆堡 r = 8）
    for dir in [[1i64, 0], [-1, 0], [0, 1], [0, -1]] {
        let [ux, uz] = dir;
        let [px, pz] = [-uz, ux];
        // 圆堡入口净空
        for t in 7..=10 {
            for w in -1..=1 {
                for y in floor_y + 1..=floor_y + 4 {
                    out.set(
                        Pass::Excavate,
                        [ax + ux * t + px * w, y, az + uz * t + pz * w],
                        m.air,
                        true,
                    );
                }
            }
        }
        // 抛物石拱桥（跨度 14，矢高 3）
        for s in 0..=14i64 {
            let t = 9 + s;
            let arch_dy = arch_curve_y(s, 14, 3);
            let deck_y = floor_y;
            for w in -2..=2 {
                let wx = ax + ux * t + px * w;
                let wz = az + uz * t + pz * w;
                let blk = if w.abs() == 2 {
                    m.ruin_pillar
                } else {
                    m.ruin_floor
                };
                out.set(Pass::Foundation, [wx, deck_y, wz], blk, true);
                if w.abs() <= 1 {
                    for cy in 1..=4 {
                        out.set(Pass::Excavate, [wx, deck_y + cy, wz], m.air, true);
                    }
                } else if s % 3 == 0 {
                    out.set(Pass::Fixtures, [wx, deck_y + 1, wz], m.lantern, true);
                } else {
                    out.set(Pass::Shell, [wx, deck_y + 1, wz], m.fence, true);
                }
                // 桥腹支撑拱肋
                if w.abs() == 1 || w == 0 {
                    out.set(
                        Pass::Foundation,
                        [wx, deck_y - 4 + arch_dy, wz],
                        m.deep_stone,
                        false,
                    );
                }
            }
        }
    }

    // 3. 外环弧形街廊（r = 22..=28，y = floor_y..=floor_y + 7）
    let r_in2 = 22i64 * 22;
    let r_out2 = 28i64 * 28;
    for dz in -28..=28i64 {
        for dx in -28..=28i64 {
            let d2 = dx * dx + dz * dz;
            if d2 < r_in2 || d2 > r_out2 {
                continue;
            }
            let (wx, wz) = (ax + dx, az + dz);
            // 街廊地面
            let floor_blk = if !(23 * 23..=27 * 27).contains(&d2) {
                m.ruin_brick
            } else {
                m.ruin_floor
            };
            out.set(Pass::Foundation, [wx, floor_y, wz], floor_blk, true);
            // 街廊净空（y = floor_y+1..=floor_y+5）
            for y in floor_y + 1..=floor_y + 5 {
                out.set(Pass::Excavate, [wx, y, wz], m.air, false);
            }
            // 顶部环檐
            if (23 * 23..=27 * 27).contains(&d2) {
                out.set(Pass::Shell, [wx, floor_y + 6, wz], m.deep_stone, false);
            }
            // 外侧立柱与低护栏
            if d2 >= 27 * 27 && (dx + dz).rem_euclid(5) == 0 {
                for y in floor_y + 1..=floor_y + 6 {
                    out.set(Pass::Shell, [wx, y, wz], m.ruin_pillar, false);
                }
            } else if d2 <= 23 * 23 && (dx.abs() > 2 && dz.abs() > 2) {
                out.set(
                    Pass::Shell,
                    [wx, floor_y + 1, wz],
                    m.ruin_brick_cracked,
                    false,
                );
            }
        }
    }

    // 4. 4 座对角承重巨柱锚定溶洞顶底（y = 14..=46）
    for [sx, sz] in [[-18i64, -18], [18, -18], [-18, 18], [18, 18]] {
        for y in base_y..=top_y {
            for oz in -1..=1 {
                for ox in -1..=1 {
                    let blk = if ox == 0 && oz == 0 {
                        m.deep_stone
                    } else if y % 6 == 0 {
                        m.ruin_pillar
                    } else {
                        m.ruin_brick
                    };
                    out.set(
                        Pass::Foundation,
                        [ax + sx + ox, y, az + sz + oz],
                        blk,
                        false,
                    );
                }
            }
        }
        out.set(
            Pass::Fixtures,
            [
                ax + sx,
                floor_y + 3,
                az + sz + (if sz > 0 { -2 } else { 2 }),
            ],
            m.glow_fern,
            true,
        );
    }

    // 5. 圆堡顶级藏宝室、工作台与外环补给点
    let treasury = [ax, floor_y + 1, az - 2];
    let sealed = [ax, floor_y + 1, az + 2];
    out.set(Pass::Fixtures, treasury, m.chest, true);
    out.ensure_chest_clear(treasury, m.air);
    out.set(Pass::Fixtures, sealed, m.sealed_chest, true);
    out.ensure_chest_clear(sealed, m.air);
    out.set(Pass::Fixtures, [ax - 3, floor_y + 1, az], m.workbench, true);
    out.set(Pass::Fixtures, [ax + 3, floor_y + 1, az], m.furnace, true);
    out.set(
        Pass::Fixtures,
        [ax - 2, floor_y + 1, az - 2],
        m.iron_block,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 2, floor_y + 1, az - 2],
        m.copper_block,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax, floor_y + 7, az],
        m.lantern_hanging,
        true,
    );
    out.fires.push([ax + 3, floor_y + 1, az]);

    // 弧形街廊兵营补给角
    for [bx, bz] in [[ax + 25, az], [ax - 25, az]] {
        out.set(Pass::Fixtures, [bx, floor_y + 1, bz], m.chest, true);
        out.ensure_chest_clear([bx, floor_y + 1, bz], m.air);
        out.set(Pass::Fixtures, [bx, floor_y + 1, bz + 2], m.bed, true);
        out.set(
            Pass::Fixtures,
            [bx, floor_y + 4, bz],
            m.lantern_hanging,
            true,
        );
    }

    // 底部安全着陆平台与通向北桥的直梯
    for dz in -3..=3 {
        for dx in -3..=3 {
            out.set(
                Pass::Foundation,
                [ax + dx, base_y, az + dz],
                m.ruin_floor,
                true,
            );
            for y in base_y + 1..=base_y + 3 {
                out.set(Pass::Excavate, [ax + dx, y, az + dz], m.air, true);
            }
        }
    }
    for y in base_y + 1..=floor_y {
        out.set(Pass::Excavate, [ax, y, az - 4], m.air, true);
        out.set(Pass::Fixtures, [ax, y, az - 5], m.ladder, true);
    }
    out.set(Pass::Fixtures, [ax + 2, base_y + 1, az], m.glow_fern, true);
}
