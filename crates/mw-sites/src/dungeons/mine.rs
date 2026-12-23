//! 多层竖井废矿地牢（`dungeon_shaft_mine`，`44×44×42`，3–4 层）。
//!
//! 中心贯通多层垂直提升竖井（木桁架/悬梯/底坑安全水池），辐射 `rail`/`rail_booster`+`cart`
//! 巷道、休息窝棚、二层 `tnt` 爆破回竖井滑道与可选 `SignalSlot` 信号槽位。

use super::{DungeonOutput, DungeonParams};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

pub(crate) fn build(
    seed: i64,
    site: &PlannedSite,
    p: DungeonParams,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut DungeonOutput,
) {
    let m = &palette.dungeons;
    let [ax, ay, az] = site.anchor;
    let surf = height.surface(seed, ax, az).clamp(24, 240);
    let tiers = i64::from(p.tiers.clamp(3, 4));
    let bottom_y = (surf - 6 - tiers * 8).max(6);
    let top_land = (surf - 8).max(bottom_y + 18);
    let lowest_tier = (top_land - (tiers - 1) * 8).max(bottom_y + 2);
    let mid_y = (top_land - 8).max(lowest_tier);

    // 1. 地表矿架入口：圆石井口裙边、双木门架、人字斜坡木棚顶、延伸铁轨与警示灯柱。
    for dz in -2..=2i64 {
        for dx in -2..=2i64 {
            if dx.abs() <= 1 && dz.abs() <= 1 {
                continue;
            }
            out.set(Pass::Foundation, [ax + dx, surf, az + dz], m.cobble, true);
        }
    }
    for dy in 1..=3 {
        for dx in [-2i64, 2] {
            out.set(Pass::Shell, [ax + dx, surf + dy, az - 2], m.log, true);
            out.set(Pass::Shell, [ax + dx, surf + dy, az + 2], m.log, true);
        }
    }
    for dx in -2..=2 {
        out.set(Pass::Shell, [ax + dx, surf + 4, az - 2], m.planks, true);
        out.set(Pass::Shell, [ax + dx, surf + 4, az + 2], m.planks, true);
    }
    // 人字斜坡木棚顶（保持竖井正上方 dx=0, dz=-1..=1 净空，屋脊抬升至 surf+5）。
    for dz in -2..=2i64 {
        for dx in -3..=3i64 {
            if dx == 0 {
                if dz.abs() <= 1 {
                    out.set(Pass::Excavate, [ax, surf + 4, az + dz], m.air, true);
                }
                continue;
            }
            let roof = if dx.abs() == 3 {
                palette.huts.plank_slab
            } else {
                m.planks
            };
            out.set(Pass::Shell, [ax + dx, surf + 4, az + dz], roof, true);
        }
        out.set(Pass::Shell, [ax, surf + 5, az + dz], m.planks, true);
    }
    out.set(Pass::Fixtures, [ax + 2, surf + 1, az + 3], m.lantern, true);
    out.set(Pass::Fixtures, [ax - 2, surf + 1, az + 3], m.torch, true);
    for dz in 2..=6i64 {
        let g = height.surface(seed, ax, az + dz);
        out.set(Pass::Foundation, [ax, g, az + dz], m.cobble, true);
        let rail = if dz == 4 { m.rail_booster } else { m.rail };
        out.set(Pass::Fixtures, [ax, g + 1, az + dz], rail, true);
    }
    let g_end = height.surface(seed, ax, az + 7);
    out.set(Pass::Foundation, [ax, g_end, az + 7], m.cobble, true);
    out.set(Pass::Shell, [ax, g_end + 1, az + 7], m.log, true);
    let g_post = height.surface(seed, ax + 2, az + 6);
    out.set(Pass::Foundation, [ax + 2, g_post, az + 6], m.cobble, true);
    out.set(Pass::Fixtures, [ax + 2, g_post + 1, az + 6], m.fence, true);
    out.set(Pass::Fixtures, [ax + 2, g_post + 2, az + 6], m.fence, true);
    out.set(
        Pass::Fixtures,
        [ax + 2, g_post + 3, az + 6],
        m.lantern,
        true,
    );
    let g_crate = height.surface(seed, ax - 2, az + 4);
    out.set(Pass::Foundation, [ax - 2, g_crate, az + 4], m.cobble, true);
    out.set(Pass::Fixtures, [ax - 2, g_crate + 1, az + 4], m.chest, true);
    let g_rail_guard = height.surface(seed, ax - 2, az + 5);
    out.set(
        Pass::Fixtures,
        [ax - 2, g_rail_guard + 1, az + 5],
        m.fence,
        true,
    );

    // 2. 中心贯通垂直提升竖井 + 木桁架 + 悬梯 + 底坑安全水池。
    out.entry_shaft([ax, az], surf, bottom_y + 1, m.cobble, m.ladder, m.air);
    for y in (bottom_y..=top_land).step_by(4) {
        for dx in [-1i64, 1] {
            out.set(Pass::Shell, [ax + dx, y, az - 2], m.log, false);
            out.set(Pass::Shell, [ax + dx, y, az + 2], m.log, false);
        }
    }
    // 底坑 3×3 安全落水池，周围石底密闭防止渗漏。
    out.fill(
        Pass::Foundation,
        [ax - 2, bottom_y - 1, az - 2],
        [ax + 2, bottom_y - 1, az + 2],
        m.deep_stone,
        true,
    );
    out.fill(
        Pass::Foundation,
        [ax - 1, bottom_y, az - 1],
        [ax + 1, bottom_y, az + 1],
        m.water,
        true,
    );

    // 3. 多层辐射铁轨巷道、矿车与木拱支架。
    for tier_idx in 0..tiers {
        let ty = (top_land - tier_idx * 8).max(bottom_y + 2);
        let reach = 14 + (tier_idx % 2) * 4;
        // 东西主巷道。
        out.hollow(
            [ax - reach, ty - 1, az - 2],
            [ax + reach, ty + 4, az + 2],
            m.stone,
            m.cobble,
            m.air,
        );
        // 与中心竖井贯通。
        out.fill(
            Pass::Excavate,
            [ax - 2, ty, az - 1],
            [ax + 2, ty + 2, az + 1],
            m.air,
            true,
        );
        for dx in (-reach + 2)..=(reach - 2) {
            if dx.abs() <= 1 {
                continue;
            }
            let rail = if dx.abs() % 6 == 0 {
                m.rail_booster
            } else {
                m.rail
            };
            out.set(Pass::Fixtures, [ax + dx, ty, az], rail, true);
            if dx.rem_euclid(4) == 0 {
                out.set(Pass::Shell, [ax + dx, ty + 2, az - 1], m.log, false);
                out.set(Pass::Shell, [ax + dx, ty + 2, az + 1], m.log, false);
                out.set(Pass::Shell, [ax + dx, ty + 3, az - 1], m.log, false);
                out.set(Pass::Shell, [ax + dx, ty + 3, az], m.log, false);
                out.set(Pass::Shell, [ax + dx, ty + 3, az + 1], m.log, false);
                out.set(Pass::Fixtures, [ax + dx, ty + 2, az], m.torch, true);
            }
        }
        out.set(Pass::Fixtures, [ax + reach - 3, ty + 1, az], m.cart, true);
        // 矿脉装饰。
        out.set(Pass::Shell, [ax - reach, ty + 1, az - 1], m.ore_iron, false);
        out.set(Pass::Shell, [ax - reach, ty + 1, az + 1], m.ore_coal, false);
        out.set(
            Pass::Shell,
            [ax + reach, ty + 1, az - 1],
            m.ore_copper,
            false,
        );
    }

    // 4. 顶层休息窝棚（bed / furnace / workbench / chest）。
    out.hollow(
        [ax - 5, top_land - 1, az + 3],
        [ax + 5, top_land + 4, az + 12],
        m.cobble,
        m.planks,
        m.air,
    );
    out.fill(
        Pass::Excavate,
        [ax - 1, top_land, az + 2],
        [ax + 1, top_land + 2, az + 4],
        m.air,
        true,
    );
    out.set(Pass::Fixtures, [ax - 3, top_land, az + 9], m.bed, true);
    out.set(Pass::Fixtures, [ax + 3, top_land, az + 9], m.furnace, true);
    out.set(
        Pass::Fixtures,
        [ax + 2, top_land, az + 9],
        m.workbench,
        true,
    );
    out.set(Pass::Fixtures, [ax - 2, top_land, az + 10], m.chest, true);
    out.set(Pass::Fixtures, [ax, top_land + 2, az + 7], m.lantern, true);

    // 5. 二层 TNT 爆破堵墙打开回竖井捷径 + 可选 SignalSlot（对齐第 2 层巷道 mid_y）。
    out.hollow(
        [ax - 12, mid_y - 1, az - 12],
        [ax - 4, mid_y + 4, az - 4],
        m.deep_stone,
        m.cobble,
        m.air,
    );
    out.fill(
        Pass::Excavate,
        [ax - 9, mid_y, az - 4],
        [ax - 7, mid_y + 2, az - 1],
        m.air,
        true,
    );
    // 裂纹砖堵墙 + 旁置 TNT，爆破后经捷径走廊直返中心竖井北侧。
    out.fill(
        Pass::Shell,
        [ax - 4, mid_y, az - 6],
        [ax - 4, mid_y + 2, az - 5],
        m.brick_cracked,
        true,
    );
    out.fill(
        Pass::Foundation,
        [ax - 3, mid_y - 1, az - 6],
        [ax - 1, mid_y - 1, az - 2],
        m.cobble,
        true,
    );
    out.fill(
        Pass::Excavate,
        [ax - 3, mid_y, az - 6],
        [ax - 1, mid_y + 2, az - 2],
        m.air,
        true,
    );
    out.set(Pass::Fixtures, [ax - 5, mid_y, az - 6], m.tnt, true);
    // 信号槽位：有 mw-circuit 用 lever + signal_wire + signal_lamp，无则回退 torch/marker/lantern。
    out.set(
        Pass::Fixtures,
        [ax - 10, mid_y, az - 7],
        m.sig_lever(palette),
        true,
    );
    for dx in -9..=-7 {
        out.set(
            Pass::Fixtures,
            [ax + dx, mid_y, az - 7],
            m.sig_wire(palette),
            true,
        );
    }
    out.set(
        Pass::Fixtures,
        [ax - 7, mid_y + 2, az - 7],
        m.sig_lamp(palette),
        true,
    );
    // 深层宝库宝箱与不阻塞通路的封存档案柜（对齐最底层巷道 lowest_tier）。
    out.set(
        Pass::Fixtures,
        [ax - 10, mid_y, az - 10],
        m.sealed_archive,
        true,
    );
    out.hollow(
        [ax + 5, lowest_tier - 1, az - 12],
        [ax + 14, lowest_tier + 4, az - 4],
        m.deep_stone,
        m.floor,
        m.air,
    );
    out.fill(
        Pass::Excavate,
        [ax + 7, lowest_tier, az - 4],
        [ax + 9, lowest_tier + 2, az - 1],
        m.air,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 12, lowest_tier, az - 10],
        m.chest,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 10, lowest_tier + 2, az - 8],
        m.lantern_hanging,
        true,
    );
    let _ = ay;
}
