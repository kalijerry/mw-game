//! 熔岩泵室与地热熔腔（`dungeon_volcanic_pump`，`42×42×26`，仅 `r >= 240`）。
//!
//! `cooled_basalt`/`volcanic_glass`/`ruin_pillar` 殿堂；中央熔岩池井配四周冷却水廊，
//! 外环观景回廊与防火梯捷径；可选稀有矿脉经 `DungeonMats` 安全解析回退。

use super::DungeonOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

pub(crate) fn build(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut DungeonOutput,
) {
    let m = &palette.dungeons;
    let [ax, _ay, az] = site.anchor;
    let surf = height.surface(seed, ax, az).clamp(40, 230);
    let base_y = (surf - 32).clamp(10, 34);
    let floor_y = base_y + 2;
    let upper_y = base_y + 10;

    // 1. 地表玄武岩排烟管入口（锚点对齐，通向干爽外环平台）。
    for dy in 1..=4 {
        for dz in -2..=2i64 {
            for dx in -2..=2i64 {
                if dx.abs() == 2 || dz.abs() == 2 {
                    out.set(
                        Pass::Shell,
                        [ax + dx, surf + dy, az + dz],
                        m.cooled_basalt,
                        true,
                    );
                }
            }
        }
    }
    out.set(Pass::Fixtures, [ax + 2, surf + 1, az + 3], m.lantern, true);
    out.entry_shaft(
        [ax, az],
        surf,
        upper_y + 1,
        m.cooled_basalt,
        m.ladder,
        m.air,
    );

    // 2. 两层核心熔腔殿堂（`40×40×18`）。
    out.hollow(
        [ax - 20, base_y, az - 20],
        [ax + 20, base_y + 18, az + 20],
        m.cooled_basalt,
        m.deep_stone,
        m.air,
    );
    // 火山玻璃透光装饰窗与殿柱。
    for &(px, pz) in &[
        (-10i64, -10i64),
        (10, -10),
        (-10, 10),
        (10, 10),
        (-10, 0),
        (10, 0),
        (0, -10),
        (0, 10),
    ] {
        out.fill(
            Pass::Shell,
            [ax + px, base_y + 1, az + pz],
            [ax + px, base_y + 17, az + pz],
            m.pillar,
            false,
        );
    }

    // 3. 中央熔岩池井（严密石堰围护）。
    out.fill(
        Pass::Foundation,
        [ax - 6, floor_y - 1, az - 6],
        [ax + 6, floor_y - 1, az + 6],
        m.cooled_basalt,
        true,
    );
    out.fill(
        Pass::Shell,
        [ax - 6, floor_y, az - 6],
        [ax + 6, floor_y, az + 6],
        m.cooled_basalt,
        true,
    );
    out.fill(
        Pass::Foundation,
        [ax - 5, floor_y, az - 5],
        [ax + 5, floor_y, az + 5],
        m.lava,
        true,
    );
    // 四周火山玻璃隔热护窗。
    for d in -5..=5i64 {
        out.set(
            Pass::Shell,
            [ax + d, floor_y + 1, az - 6],
            m.volcanic_glass,
            true,
        );
        out.set(
            Pass::Shell,
            [ax + d, floor_y + 1, az + 6],
            m.volcanic_glass,
            true,
        );
        out.set(
            Pass::Shell,
            [ax - 6, floor_y + 1, az + d],
            m.volcanic_glass,
            true,
        );
        out.set(
            Pass::Shell,
            [ax + 6, floor_y + 1, az + d],
            m.volcanic_glass,
            true,
        );
    }

    // 4. 环形蓄水冷却槽（与熔岩池以薄石堰相隔，击破即可触发 water+lava 凝固造桥）。
    for dz in -9..=9i64 {
        for dx in -9..=9i64 {
            let edge = dx.abs().max(dz.abs());
            if (8..=9).contains(&edge) {
                out.set(Pass::Foundation, [ax + dx, floor_y, az + dz], m.water, true);
            }
        }
    }
    // 四向跨越冷却槽的玄武岩干爽栈道。
    for d in -19..=19i64 {
        if d.abs() >= 7 {
            out.set(
                Pass::Foundation,
                [ax + d, floor_y, az],
                m.cooled_basalt,
                true,
            );
            out.set(
                Pass::Foundation,
                [ax, floor_y, az + d],
                m.cooled_basalt,
                true,
            );
        }
    }
    // 外环熔岩观景回廊（高层 `upper_y`）。
    for dz in -19..=19i64 {
        for dx in -19..=19i64 {
            let edge = dx.abs().max(dz.abs());
            if (15..=19).contains(&edge) {
                out.set(
                    Pass::Foundation,
                    [ax + dx, upper_y, az + dz],
                    m.cooled_basalt,
                    true,
                );
            }
        }
    }
    // 衔接主入口竖井底部与外环平台。
    out.fill(
        Pass::Foundation,
        [ax - 3, upper_y, az - 3],
        [ax + 3, upper_y, az + 3],
        m.cooled_basalt,
        true,
    );
    out.fill(
        Pass::Foundation,
        [ax - 1, upper_y, az - 19],
        [ax + 1, upper_y, az + 19],
        m.cooled_basalt,
        true,
    );

    // 5. 四角垂直梯道 + 安全矿脉 + 宝箱与档案柜。
    for &(lx, lz) in &[(-16i64, 0i64), (16, 0)] {
        for y in floor_y..=upper_y {
            out.set(Pass::Fixtures, [ax + lx, y, az + lz], m.ladder, true);
        }
    }
    out.set(
        Pass::Shell,
        [ax - 18, floor_y + 1, az - 12],
        m.ore_sulfur,
        false,
    );
    out.set(
        Pass::Shell,
        [ax + 18, floor_y + 1, az - 12],
        m.ore_quartz,
        false,
    );
    out.set(
        Pass::Shell,
        [ax - 18, floor_y + 1, az + 12],
        m.ore_tungsten,
        false,
    );
    out.set(Pass::Fixtures, [ax + 17, floor_y + 1, az], m.chest, true);
    out.set(
        Pass::Fixtures,
        [ax - 17, upper_y + 1, az - 17],
        m.chest,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 17, upper_y + 1, az + 17],
        m.sealed_archive,
        true,
    );
    for &(lx, lz) in &[(-12i64, -12i64), (12, -12), (-12, 12), (12, 12)] {
        out.set(
            Pass::Fixtures,
            [ax + lx, upper_y + 3, az + lz],
            m.lantern_hanging,
            true,
        );
    }
}
