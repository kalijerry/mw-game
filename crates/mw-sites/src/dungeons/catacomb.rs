//! 流沙掩埋地下陵墓（`dungeon_buried_catacomb`，`38×38×24`）。
//!
//! `sandstone`/`ruin_brick` 偏对称十字古墓与四翼墓室，走廊斜倾 `red_sand`/`sand`
//! 重力塌落沙舌（开启 `TrapGravity`），`ruin_brick_cracked` 暗格逃生环路，
//! 天花板裂隙透入天光与中心厅柱后下沉密室。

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
    let surf = height.surface(seed, ax, az).clamp(38, 230);
    let base_y = (surf - 22).max(10);
    let floor_y = base_y + 1;

    // 1. 地表半埋石拱门楣入口（锚点对齐，不埋不悬）。
    for dy in 1..=3 {
        out.set(Pass::Shell, [ax - 2, surf + dy, az - 2], m.sandstone, true);
        out.set(Pass::Shell, [ax + 2, surf + dy, az - 2], m.sandstone, true);
    }
    for dx in -2..=2 {
        out.set(Pass::Shell, [ax + dx, surf + 4, az - 2], m.brick, true);
    }
    out.set(Pass::Fixtures, [ax + 2, surf + 1, az + 2], m.lantern, true);
    out.entry_shaft([ax, az], surf, floor_y, m.sandstone, m.ladder, m.air);

    // 2. 中心下沉大厅（带四角石柱与天光裂隙）。
    out.hollow(
        [ax - 8, base_y, az - 8],
        [ax + 8, base_y + 9, az + 8],
        m.sandstone,
        m.floor,
        m.air,
    );
    // 衔接主入口竖井。
    out.fill(
        Pass::Excavate,
        [ax - 1, floor_y, az - 1],
        [ax + 1, floor_y + 3, az + 1],
        m.air,
        true,
    );
    for &(px, pz) in &[(-4i64, -4i64), (4, -4), (-4, 4), (4, 4)] {
        out.fill(
            Pass::Shell,
            [ax + px, floor_y, az + pz],
            [ax + px, base_y + 8, az + pz],
            m.pillar,
            false,
        );
    }
    // 天花板天光裂隙。
    out.fill(
        Pass::Excavate,
        [ax - 1, base_y + 9, az - 1],
        [ax + 1, base_y + 9, az + 1],
        m.air,
        true,
    );

    // 3. 偏对称十字通道 + 4 翼墓室。
    let wings = [
        (
            [ax - 18, base_y, az - 5],
            [ax - 8, base_y + 6, az + 5],
            [-13, 0],
        ),
        (
            [ax + 8, base_y, az - 5],
            [ax + 18, base_y + 6, az + 5],
            [13, 0],
        ),
        (
            [ax - 5, base_y, az - 18],
            [ax + 5, base_y + 6, az - 8],
            [0, -13],
        ),
        (
            [ax - 5, base_y, az + 8],
            [ax + 5, base_y + 6, az + 18],
            [0, 13],
        ),
    ];
    for (idx, (bmin, bmax, center)) in wings.into_iter().enumerate() {
        out.hollow(bmin, bmax, m.brick, m.sandstone, m.air);
        // 与大厅打通门洞。
        let (ox, oz) = match idx {
            0 => (ax - 8, az),
            1 => (ax + 8, az),
            2 => (ax, az - 8),
            _ => (ax, az + 8),
        };
        out.fill(
            Pass::Excavate,
            [ox - 1, floor_y, oz - 1],
            [ox + 1, floor_y + 2, oz + 1],
            m.air,
            true,
        );
        out.set(
            Pass::Fixtures,
            [ax + center[0], floor_y + 3, az + center[1]],
            m.lantern_hanging,
            true,
        );
    }

    // 4. TrapGravity 斜倾沙舌（悬空 red_sand/sand，受 protected 保护不被风化替换）。
    for step in 0..3i64 {
        let sy = floor_y + 3 - step;
        out.set(Pass::Shell, [ax - 11 + step, sy, az - 2], m.red_sand, true);
        out.set(Pass::Shell, [ax + 11 - step, sy, az + 2], m.sand, true);
    }

    // 5. ruin_brick_cracked 暗格逃生环路（东翼 <-> 南翼）。
    out.hollow(
        [ax + 5, base_y, az + 5],
        [ax + 13, base_y + 5, az + 13],
        m.brick,
        m.sandstone,
        m.air,
    );
    out.fill(
        Pass::Shell,
        [ax + 9, floor_y, az + 5],
        [ax + 10, floor_y + 2, az + 5],
        m.brick_cracked,
        true,
    );
    out.fill(
        Pass::Shell,
        [ax + 5, floor_y, az + 9],
        [ax + 5, floor_y + 2, az + 10],
        m.brick_cracked,
        true,
    );

    // 6. 翼室陪葬箱、中心厅柱后下沉密室主箱与不阻塞路径的封存档案柜。
    out.set(Pass::Fixtures, [ax - 15, floor_y, az], m.chest, true);
    out.set(Pass::Fixtures, [ax + 15, floor_y, az], m.chest, true);
    out.set(
        Pass::Fixtures,
        [ax, floor_y, az - 15],
        m.sealed_archive,
        true,
    );
    out.set(Pass::Fixtures, [ax + 11, floor_y, az + 11], m.torch, true);
    out.set(Pass::Fixtures, [ax, floor_y, az + 15], m.marker, true);
}
