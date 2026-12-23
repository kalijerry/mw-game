//! 奇观 4：`wonder_rift_obelisk`（维度裂隙方尖碑）。
//!
//! 基座 `17×17`、`H = 32` 的阶梯黑色方尖碑：
//! 破损石爪护柱拱卫中央斜向断开、微悬漂浮的碑体，断口嵌 `UNBREAKABLE` 的
//! `realm_seal_stone` / `realm_gate_frame` / `realm_gate_core`（冷紫微光 5）。
//! 纯底座内为探索奇观与高阶遗物箱，绝不引用或触发未注册外域维度。

use super::WonderOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

pub(super) fn build(
    site: &PlannedSite,
    _height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut WonderOutput,
) {
    let m = &palette.wonders;
    let [ax, ay, az] = site.anchor;

    // 1. 三层退台基座（17×17 → 13×13 → 9×9，dy = -3..=3）
    for dy in -3..=0i64 {
        for dz in -8..=8i64 {
            for dx in -8..=8i64 {
                let blk = if dy == 0 && (dx.abs() == 8 || dz.abs() == 8) {
                    m.cooled_basalt
                } else {
                    m.deep_stone
                };
                out.set(Pass::Foundation, [ax + dx, ay + dy, az + dz], blk, false);
            }
        }
    }
    for dz in -6..=6i64 {
        for dx in -6..=6i64 {
            let blk = if dx.abs() == 6 || dz.abs() == 6 {
                m.volcanic_glass
            } else {
                m.ruin_floor
            };
            out.set(Pass::Foundation, [ax + dx, ay + 1, az + dz], blk, false);
        }
    }
    for dy in 2..=3i64 {
        for dz in -4..=4i64 {
            for dx in -4..=4i64 {
                let blk = if (dx.abs() == 4 || dz.abs() == 4) && dy == 3 {
                    m.deep_stone
                } else {
                    m.volcanic_glass
                };
                out.set(Pass::Foundation, [ax + dx, ay + dy, az + dz], blk, false);
            }
        }
    }
    // 清理平台上方净空
    out.fill(
        Pass::Excavate,
        [ax - 7, ay + 2, az - 7],
        [ax + 7, ay + 6, az + 7],
        m.air,
        false,
    );
    // 重新铺回 9×9 内台与四向台阶
    for dy in 2..=3i64 {
        for dz in -4..=4 {
            for dx in -4..=4 {
                out.set(
                    Pass::Foundation,
                    [ax + dx, ay + dy, az + dz],
                    m.deep_stone,
                    true,
                );
            }
        }
    }
    for dir in [[1i64, 0], [-1, 0], [0, 1], [0, -1]] {
        let [ux, uz] = dir;
        for w in -1..=1 {
            let [px, pz] = [-uz * w, ux * w];
            out.set(
                Pass::Foundation,
                [ax + ux * 5 + px, ay + 2, az + uz * 5 + pz],
                m.ruin_floor,
                true,
            );
            out.set(
                Pass::Excavate,
                [ax + ux * 5 + px, ay + 3, az + uz * 5 + pz],
                m.air,
                true,
            );
        }
    }

    // 2. 四角破损石爪护柱（±6, ±6，向内微倾）
    for (idx, [sx, sz]) in [[-1i64, -1], [1, -1], [-1, 1], [1, 1]].iter().enumerate() {
        let top_h = 9 + (idx as i64 % 3);
        for dy in 1..=top_h {
            let lean = if dy >= 7 { 1 } else { 0 };
            let px = ax + sx * (6 - lean);
            let pz = az + sz * (6 - lean);
            let blk = if dy == top_h {
                m.cooled_basalt
            } else if dy % 4 == 0 {
                m.ruin_pillar
            } else {
                m.deep_stone
            };
            out.set(Pass::Shell, [px, ay + dy, pz], blk, false);
        }
        out.set(
            Pass::Fixtures,
            [ax + sx * 5, ay + top_h + 1, az + sz * 5],
            m.lantern,
            true,
        );
    }

    // 3. 下段黑色方尖碑（dy = 4..=13）
    for dy in 4..=13i64 {
        let hw: i64 = if dy <= 7 { 2 } else { 1 };
        for dz in -hw..=hw {
            for dx in -hw..=hw {
                let blk = if dx.abs() == hw && dz.abs() == hw {
                    m.deep_stone
                } else {
                    m.volcanic_glass
                };
                out.set(Pass::Shell, [ax + dx, ay + dy, az + dz], blk, false);
            }
        }
    }

    // 4. 斜向裂隙悬断层（dy = 14..=18，嵌入 UNBREAKABLE 领域契约件，无未注册维度跳转）
    out.set(Pass::Fixtures, [ax, ay + 14, az], m.realm_seal_stone, true);
    for [ox, oz] in [[-1i64, 0], [1, 0], [0, -1], [0, 1]] {
        out.set(
            Pass::Fixtures,
            [ax + ox, ay + 14, az + oz],
            m.realm_gate_frame,
            true,
        );
        out.set(
            Pass::Fixtures,
            [ax + ox, ay + 18, az + oz],
            m.realm_gate_frame,
            true,
        );
    }
    for dy in 15..=17i64 {
        out.set(Pass::Fixtures, [ax, ay + dy, az], m.realm_gate_core, true);
        for [ox, oz] in [[-1i64, -1], [1, -1], [-1, 1], [1, 1]] {
            out.set(
                Pass::Fixtures,
                [ax + ox, ay + dy, az + oz],
                m.realm_seal_stone,
                true,
            );
        }
    }

    // 5. 上段微悬断开方尖碑尖端（dy = 19..=31）
    for dy in 19..=31i64 {
        let hw = if dy <= 25 { 1 } else { 0 };
        for dz in -hw..=hw {
            for dx in -hw..=hw {
                let blk = if dy == 19 {
                    m.realm_seal_stone
                } else if dy >= 29 {
                    m.cooled_basalt
                } else {
                    m.volcanic_glass
                };
                out.set(Pass::Shell, [ax + dx, ay + dy, az + dz], blk, dy == 19);
            }
        }
    }

    // 6. 可达外阶高阶遗物箱（确保四周与顶面净空，不被任何 UNBREAKABLE 方块阻挡）
    let relic = [ax, ay + 2, az + 6];
    let supply = [ax, ay + 2, az - 6];
    out.set(Pass::Foundation, [ax, ay + 1, az + 6], m.iron_block, true);
    out.set(Pass::Fixtures, relic, m.sealed_chest, true);
    out.ensure_chest_clear(relic, m.air);
    out.set(Pass::Fixtures, supply, m.chest, true);
    out.ensure_chest_clear(supply, m.air);
}
