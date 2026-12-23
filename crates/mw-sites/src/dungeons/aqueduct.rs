//! 淹没引水渠与沉没金库（`dungeon_sunken_aqueduct`，`52×28×26`）。
//!
//! 高挑石拱引水廊道配半淹水渠与维修石沿、两座水窖、沉没圆厅金库、
//! 可选 `SignalSlot` 闸阀控制室（无电路时降级为活板门/木门/标石）以及干爽维修竖井捷径。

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
    let surf = height.surface(seed, ax, az).clamp(40, 220);
    let base_y = (surf - 22).clamp(28, 54);
    let walk_y = base_y + 2;

    // 1. 地表半埋闸亭入口（锚点对齐，通向干爽维修平台）。
    out.hollow(
        [ax - 3, surf - 1, az - 3],
        [ax + 3, surf + 4, az + 3],
        m.limestone,
        m.moss_stone,
        m.air,
    );
    out.fill(
        Pass::Excavate,
        [ax - 1, surf, az + 3],
        [ax + 1, surf + 2, az + 3],
        m.air,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax, surf + 3, az + 2],
        m.lantern_hanging,
        true,
    );
    out.entry_shaft([ax, az], surf, walk_y, m.brick, m.ladder, m.air);

    // 2. 主引水廊道（长 44，东西展开，两侧干爽维修石沿 + 中央半淹水槽）。
    out.hollow(
        [ax - 22, base_y, az - 5],
        [ax + 22, base_y + 8, az + 5],
        m.limestone,
        m.moss_stone,
        m.air,
    );
    // 两侧维修石沿。
    out.fill(
        Pass::Foundation,
        [ax - 21, base_y + 1, az - 4],
        [ax + 21, base_y + 1, az - 3],
        m.brick,
        true,
    );
    out.fill(
        Pass::Foundation,
        [ax - 21, base_y + 1, az + 3],
        [ax + 21, base_y + 1, az + 4],
        m.brick,
        true,
    );
    // 中央半淹水渠（严格约束在石槽内）。
    out.fill(
        Pass::Foundation,
        [ax - 18, base_y + 1, az - 2],
        [ax + 14, base_y + 1, az + 2],
        m.water,
        true,
    );
    // 石拱肋条与悬挂灯笼。
    for dx in (-18i64..=18).step_by(6) {
        out.set(Pass::Shell, [ax + dx, base_y + 6, az - 3], m.pillar, false);
        out.set(Pass::Shell, [ax + dx, base_y + 6, az + 3], m.pillar, false);
        out.set(Pass::Shell, [ax + dx, base_y + 7, az - 2], m.brick, false);
        out.set(Pass::Shell, [ax + dx, base_y + 7, az + 2], m.brick, false);
        out.set(
            Pass::Fixtures,
            [ax + dx, base_y + 6, az],
            m.lantern_hanging,
            true,
        );
    }
    // 衔接主入口竖井底部与北侧维修石沿（中央加设干爽砖石落脚台）。
    out.fill(
        Pass::Foundation,
        [ax - 1, base_y + 1, az - 2],
        [ax + 1, base_y + 1, az + 2],
        m.brick,
        true,
    );
    out.fill(
        Pass::Excavate,
        [ax - 1, walk_y, az - 4],
        [ax + 1, walk_y + 2, az + 4],
        m.air,
        true,
    );
    // 砂土塞块（泄水造气囊提示点，不影响主石沿干爽通行）。
    out.fill(
        Pass::Shell,
        [ax + 8, walk_y, az - 2],
        [ax + 8, walk_y + 2, az + 2],
        m.sand,
        true,
    );

    // 3. 北南两座水窖。
    for (sign, has_chest) in [(-1i64, true), (1i64, false)] {
        let z0 = if sign < 0 { az - 13 } else { az + 5 };
        let z1 = if sign < 0 { az - 5 } else { az + 13 };
        out.hollow(
            [ax - 14, base_y, z0],
            [ax - 4, base_y + 7, z1],
            m.moss_stone,
            m.brick,
            m.air,
        );
        out.fill(
            Pass::Excavate,
            [ax - 10, walk_y, if sign < 0 { az - 5 } else { az + 5 }],
            [ax - 8, walk_y + 2, if sign < 0 { az - 4 } else { az + 4 }],
            m.air,
            true,
        );
        let pool_z = if sign < 0 { az - 10 } else { az + 10 };
        out.fill(
            Pass::Foundation,
            [ax - 12, base_y + 1, pool_z - 1],
            [ax - 6, base_y + 1, pool_z + 1],
            m.water,
            true,
        );
        if has_chest {
            out.set(Pass::Fixtures, [ax - 12, walk_y, az - 12], m.chest, true);
            out.set(
                Pass::Fixtures,
                [ax - 9, walk_y + 3, az - 9],
                m.lantern,
                true,
            );
        } else {
            // 可选 SignalSlot 闸阀控制室（无 mw-circuit 时降级为 hatch/door/marker）。
            out.set(
                Pass::Fixtures,
                [ax - 11, walk_y, az + 8],
                m.sig_plate(palette),
                true,
            );
            out.set(
                Pass::Fixtures,
                [ax - 10, walk_y, az + 8],
                m.sig_wire_blue(palette),
                true,
            );
            out.set(
                Pass::Fixtures,
                [ax - 9, walk_y, az + 8],
                m.sig_latch(palette),
                true,
            );
            out.set(
                Pass::Fixtures,
                [ax - 8, walk_y + 1, az + 8],
                m.sig_lamp(palette),
                true,
            );
            out.set(Pass::Fixtures, [ax - 7, walk_y, az + 8], m.marker, true);
        }
    }

    // 4. 东端沉没圆厅金库（高台干爽宝箱，免除溺水风险）。
    out.hollow(
        [ax + 14, base_y, az - 7],
        [ax + 25, base_y + 9, az + 7],
        m.brick,
        m.floor,
        m.air,
    );
    out.fill(
        Pass::Excavate,
        [ax + 14, walk_y, az - 4],
        [ax + 15, walk_y + 3, az + 4],
        m.air,
        true,
    );
    out.fill(
        Pass::Foundation,
        [ax + 18, base_y + 1, az - 2],
        [ax + 22, walk_y, az + 2],
        m.brick,
        true,
    );
    out.set(Pass::Fixtures, [ax + 20, walk_y + 1, az], m.chest, true);
    out.set(
        Pass::Fixtures,
        [ax + 23, walk_y, az - 5],
        m.sealed_archive,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 20, base_y + 7, az],
        m.lantern_hanging,
        true,
    );

    // 5. 金库后方干爽维修竖井捷径直通地表。
    let sx = ax + 22;
    let s_surf = height.surface(seed, sx, az).clamp(walk_y + 4, 240);
    out.entry_shaft([sx, az], s_surf, walk_y, m.brick, m.ladder, m.air);
    out.set(Pass::Fixtures, [sx, s_surf + 1, az + 2], m.hatch, true);
}
