//! 冰裂深渊回廊（`dungeon_glacial_fissure`，`22×56×32`，仅 `r >= 240`）。
//!
//! 折线狭长冰裂谷，两侧半透明 `ice` 隔墙直接剧透侧室宝箱与捷径，
//! 绕至上游薄冰/`snow` 处凿开进入；多层冰桥与木栈桥相连，底封寒潭。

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
    let surf = height.surface(seed, ax, az).clamp(46, 230);
    let base_y = (surf - 26).clamp(22, 52);
    let low_walk = base_y + 2;
    let high_walk = base_y + 10;

    // 1. 地表冰棱裂口入口（锚点对齐，不埋不悬）。
    for dy in 1..=3 {
        out.set(Pass::Shell, [ax - 3, surf + dy, az - 2], m.ice, true);
        out.set(Pass::Shell, [ax + 3, surf + dy, az + 2], m.ice, true);
    }
    out.set(Pass::Shell, [ax - 2, surf + 1, az + 2], m.snow, true);
    out.set(Pass::Fixtures, [ax + 2, surf + 1, az + 2], m.lantern, true);
    out.entry_shaft([ax, az], surf, low_walk + 1, m.permafrost, m.ladder, m.air);

    // 2. 折线狭长裂谷主廊道（南北向 `Z = -26..=26`，宽 `±5`）。
    out.hollow(
        [ax - 5, base_y, az - 26],
        [ax + 5, base_y + 16, az + 26],
        m.permafrost,
        m.ice,
        m.air,
    );
    // 底封寒潭（严格约束在主廊底部石槽内）。
    out.fill(
        Pass::Foundation,
        [ax - 4, base_y + 1, az - 24],
        [ax + 4, base_y + 1, az + 24],
        m.water,
        true,
    );
    // 两侧低层寒霜通行石沿，确保无需涉水或挖冰也能直达上下游。
    out.fill(
        Pass::Foundation,
        [ax - 4, low_walk, az - 24],
        [ax - 3, low_walk, az + 24],
        m.ice,
        true,
    );
    out.fill(
        Pass::Foundation,
        [ax + 3, low_walk, az - 24],
        [ax + 4, low_walk, az + 24],
        m.permafrost,
        true,
    );
    // 衔接主入口竖井底部与栈桥。
    out.fill(
        Pass::Foundation,
        [ax - 3, low_walk, az - 2],
        [ax + 3, low_walk, az + 2],
        m.planks,
        true,
    );
    out.fill(
        Pass::Excavate,
        [ax - 2, low_walk + 1, az - 2],
        [ax + 2, low_walk + 3, az + 2],
        m.air,
        true,
    );

    // 3. 多层冰桥与木栈桥交叉跨越裂谷。
    for dz in [-14i64, -4, 8, 18] {
        let bridge_mat = if dz.rem_euclid(2) == 0 {
            m.planks
        } else {
            m.ice
        };
        let by = if dz == -4 || dz == 18 {
            high_walk
        } else {
            low_walk
        };
        out.fill(
            Pass::Foundation,
            [ax - 4, by, az + dz - 1],
            [ax + 4, by, az + dz + 1],
            bridge_mat,
            true,
        );
        out.set(
            Pass::Fixtures,
            [ax, by + 3, az + dz],
            m.lantern_hanging,
            true,
        );
    }
    // 两侧垂直木梯连接低层冰沿与高层栈桥。
    for y in low_walk..=high_walk {
        out.set(Pass::Fixtures, [ax - 3, y, az + 14], m.ladder, true);
        out.set(Pass::Fixtures, [ax + 3, y, az - 18], m.ladder, true);
    }
    // 高层悬空木栈桥纵贯南北构成捷径回环（延伸至北端竖井口）。
    out.fill(
        Pass::Foundation,
        [ax - 2, high_walk, az - 23],
        [ax + 2, high_walk, az + 19],
        m.planks,
        true,
    );
    out.set(Pass::Fixtures, [ax, high_walk + 1, az], m.frost_moss, true);

    // 4. 两侧半透明冰隔墙剧透侧室宝箱 + 上游薄雪破口。
    out.hollow(
        [ax - 10, low_walk - 1, az - 14],
        [ax - 5, low_walk + 5, az - 4],
        m.permafrost,
        m.ice,
        m.air,
    );
    // 半透明 ice 剧透墙面向主廊。
    out.fill(
        Pass::Shell,
        [ax - 5, low_walk + 1, az - 12],
        [ax - 5, low_walk + 3, az - 6],
        m.ice,
        true,
    );
    // 上游薄雪可凿破入口。
    out.fill(
        Pass::Shell,
        [ax - 5, low_walk + 1, az - 13],
        [ax - 5, low_walk + 2, az - 13],
        m.snow,
        true,
    );
    out.set(Pass::Fixtures, [ax - 8, low_walk, az - 9], m.chest, true);
    out.set(
        Pass::Fixtures,
        [ax - 7, low_walk + 2, az - 9],
        m.lantern,
        true,
    );

    // 东侧深端核心冰封宝库（同样透冰剧透 + 薄冰入口）。
    out.hollow(
        [ax + 5, low_walk - 1, az + 10],
        [ax + 10, low_walk + 5, az + 22],
        m.permafrost,
        m.ice,
        m.air,
    );
    out.fill(
        Pass::Shell,
        [ax + 5, low_walk + 1, az + 12],
        [ax + 5, low_walk + 3, az + 20],
        m.ice,
        true,
    );
    out.fill(
        Pass::Shell,
        [ax + 5, low_walk + 1, az + 11],
        [ax + 5, low_walk + 2, az + 11],
        m.snow,
        true,
    );
    out.set(Pass::Fixtures, [ax + 8, low_walk, az + 17], m.chest, true);
    out.set(
        Pass::Fixtures,
        [ax + 8, low_walk, az + 20],
        m.sealed_archive,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 8, low_walk + 3, az + 16],
        m.lantern,
        true,
    );

    // 5. 北端捷径回环直返地表冰口。
    let sx = ax;
    let sz = az - 22;
    let s_surf = height.surface(seed, sx, sz).clamp(high_walk + 4, 240);
    out.entry_shaft(
        [sx, sz],
        s_surf,
        high_walk + 1,
        m.permafrost,
        m.ladder,
        m.air,
    );
}
