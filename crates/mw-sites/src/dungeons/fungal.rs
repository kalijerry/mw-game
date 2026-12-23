//! 菌光深穴圣殿（`dungeon_fungal_sanctuary`，`48×48×26`）。
//!
//! 借用 `CAVERN_TOP = 40` 大空腔构筑 3 层阶梯圆穹、苔石环形祭坛、木藤吊桥与破损石柱攀升；
//! 底座默认使用 `glow_fern`、`spore_bulb`、`specialty_deep_glow_lichen`、`specialty_near_spore_bloom`，
//! 仅在宿主注入 `late_terrain` 时叠加 `cave_moss`/`glow_mushroom`/`cave_crystal`/石笋钟乳石。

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
    let surf = height.surface(seed, ax, az).clamp(44, 230);
    let base_y = (surf - 30).clamp(18, 42);
    let tier1 = base_y + 2;
    let tier2 = base_y + 9;
    let tier3 = base_y + 16;
    let moss_accent = m.cave_moss(palette);

    // 1. 地表天坑裂隙与垂藤入口（锚点对齐，不埋不悬）。
    for dy in 0..=2 {
        for dz in -3..=3 {
            for dx in -3..=3 {
                let d2 = dx * dx + dz * dz;
                if d2 <= 5 {
                    out.set(Pass::Excavate, [ax + dx, surf + dy, az + dz], m.air, true);
                } else if d2 <= 10 && dy == 0 {
                    out.set(Pass::Shell, [ax + dx, surf, az + dz], moss_accent, true);
                }
            }
        }
    }
    out.entry_shaft([ax, az], surf, tier1 + 1, m.moss_stone, m.ladder, m.air);
    for dy in 1..=5 {
        out.set(Pass::Fixtures, [ax + 2, tier3 + dy, az], m.vine, true);
        out.set(Pass::Fixtures, [ax - 2, tier3 + dy, az], m.vine, true);
    }

    // 2. 三层阶梯圆穹主空腔（半径 18 / 14 / 10）。
    for &(y0, y1, r) in &[
        (base_y, tier2, 18i64),
        (tier2, tier3, 14),
        (tier3, tier3 + 7, 10),
    ] {
        for y in y0..=y1 {
            for dz in -r..=r {
                for dx in -r..=r {
                    let d2 = dx * dx + dz * dz;
                    if d2 > r * r {
                        continue;
                    }
                    let shell = y == y0 || y == y1 || d2 >= (r - 1) * (r - 1);
                    if shell {
                        let blk = if y == y0 {
                            moss_accent
                        } else if (dx + dz + y).rem_euclid(5) == 0 {
                            m.limestone
                        } else {
                            m.deep_stone
                        };
                        out.set(Pass::Shell, [ax + dx, y, az + dz], blk, false);
                    } else {
                        out.set(Pass::Excavate, [ax + dx, y, az + dz], m.air, false);
                    }
                }
            }
        }
    }

    // 3. 底层苔石环形祭坛（主箱位于中央台座，四周畅通）。
    for dz in -6..=6i64 {
        for dx in -6..=6i64 {
            let d2 = dx * dx + dz * dz;
            if (9..=36).contains(&d2) {
                out.set(
                    Pass::Foundation,
                    [ax + dx, tier1 - 1, az + dz],
                    moss_accent,
                    true,
                );
            }
            if d2 <= 4 {
                out.set(
                    Pass::Foundation,
                    [ax + dx, tier1, az + dz],
                    m.moss_stone,
                    true,
                );
            }
        }
    }
    out.set(Pass::Fixtures, [ax + 4, tier1, az], m.chest, true);
    out.set(Pass::Fixtures, [ax - 4, tier1, az], m.sealed_archive, true);
    // 底座默认荧光植物（无 late_terrain 时零缺块）+ 可选洞穴叠加。
    for &(dx, dz, kind) in &[
        (7i64, 0i64, 0u8),
        (-7, 0, 1),
        (0, 7, 2),
        (0, -7, 3),
        (10, 10, 0),
        (-10, 10, 1),
        (10, -10, 2),
        (-10, -10, 3),
    ] {
        let flora = match kind {
            0 => m.glow_fern,
            1 => m.spore_bulb,
            2 => m.deep_glow_lichen,
            _ => m.near_spore_bloom,
        };
        out.set(Pass::Fixtures, [ax + dx, tier1, az + dz], flora, true);
    }
    // 可选 late_terrain 叠加（未注入时回退至底座苔石/孢球/地衣/石灰岩）。
    out.set(
        Pass::Fixtures,
        [ax + 8, tier1, az + 6],
        m.cave_mushroom(palette),
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax - 8, tier1, az - 6],
        m.cave_crystal(palette),
        true,
    );
    out.set(
        Pass::Shell,
        [ax + 12, tier1, az],
        m.stalagmite(palette),
        false,
    );
    out.set(
        Pass::Shell,
        [ax + 12, tier2 + 2, az],
        m.stalactite(palette),
        false,
    );

    // 4. 中层悬廊与木藤吊桥。
    for dz in -2..=2i64 {
        for dx in -12..=12i64 {
            if dx.abs() >= 3 {
                out.set(Pass::Foundation, [ax + dx, tier2, az + dz], m.planks, true);
                if dz.abs() == 2 {
                    out.set(Pass::Fixtures, [ax + dx, tier2 + 1, az + dz], m.fence, true);
                }
            }
        }
    }
    // 悬廊补给箱与照明。
    out.set(Pass::Fixtures, [ax + 11, tier2 + 1, az], m.chest, true);
    out.set(Pass::Fixtures, [ax - 11, tier2 + 1, az], m.lantern, true);

    // 5. 破损石柱攀升（底层 -> 中层 -> 顶层）与顶部捷径石门返天坑。
    for &(px, pz, y_end) in &[(6i64, 6i64, tier2), (-6, -6, tier3)] {
        for y in tier1..=y_end {
            out.set(Pass::Shell, [ax + px, y, az + pz], m.pillar, true);
            out.set(Pass::Fixtures, [ax + px, y, az + pz + 1], m.ladder, true);
        }
    }
    out.fill(
        Pass::Foundation,
        [ax - 4, tier3, az - 4],
        [ax + 4, tier3, az + 4],
        m.planks,
        true,
    );
    out.fill(
        Pass::Excavate,
        [ax - 2, tier3 + 1, az - 2],
        [ax + 2, tier3 + 4, az + 2],
        m.air,
        true,
    );
    out.set(Pass::Fixtures, [ax + 3, tier3 + 1, az], m.door_lower, true);
    out.set(Pass::Fixtures, [ax + 3, tier3 + 2, az], m.door_upper, true);
}
