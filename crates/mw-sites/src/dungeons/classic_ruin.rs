//! 吸纳的经典四层 `3×3` 蛇形遗迹变体（`dungeon_classic_ruin`，`19×19`）。
//!
//! 轻量纯几何移植自旧 `HomeRuinStage` 风格，不修改 `crates/mw-ruins`；
//! 统一在 `"frontier"` 的 `Tier::Dungeon` 池以低权重抽取，避免与村庄穿模。

use super::DungeonOutput;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::HeightSource;

const SPIRAL: [(i64, i64); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
];
const PLATES: [i64; 5] = [0, 9, 14, 19, 24];

fn room_center(ax: i64, az: i64, room: u8) -> (i64, i64) {
    let off = |n: u8| i64::from(n) * 6 + 3 - 9;
    (ax + off(room % 3), az + off(room / 3))
}

pub(crate) fn build(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut DungeonOutput,
) {
    let m = &palette.dungeons;
    let [ax, _ay, az] = site.anchor;
    let surf = height.surface(seed, ax, az).clamp(32, 230);

    // 1. 地表四角残标与敞开 `3×3` 井口（对齐锚点，不埋不悬）。
    for dy in 1..=3 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                out.set(Pass::Excavate, [ax + dx, surf + dy, az + dz], m.air, true);
            }
        }
    }
    for &(dx, dz) in &[(-2i64, -2i64), (2, -2), (-2, 2), (2, 2)] {
        out.set(Pass::Shell, [ax + dx, surf + 1, az + dz], m.marker, true);
        out.set(Pass::Shell, [ax + dx, surf + 2, az + dz], m.marker, true);
    }

    // 2. 四层 3×3 蛇形房间布局规划。
    let mut arrival = 4u8;
    for k in 0..4usize {
        let top_y = surf - PLATES[k];
        let floor_y = surf - PLATES[k + 1];
        let roll = |slot: u32| hash3_versioned(1, seed, 0x4352_0000 + slot, ax, k as i64, az);
        let stair = (k < 3).then(|| (arrival + 1 + below(roll(0), 8) as u8) % 9);
        let mut avail: Vec<u8> = (0..9)
            .filter(|&r| r != arrival && Some(r) != stair)
            .collect();
        let chest_a = avail.remove(below(roll(1), avail.len() as u64) as usize);
        let chest_b = avail.remove(below(roll(2), avail.len() as u64) as usize);
        let archive_room = (k != 1).then(|| avail[below(roll(3), avail.len() as u64) as usize]);

        // 整层外壳砖墙与地板。
        out.hollow(
            [ax - 9, floor_y, az - 9],
            [ax + 9, top_y, az + 9],
            m.brick,
            m.floor,
            m.air,
        );
        // 内部分隔墙形成 3×3 方格房间。
        for div in [-3i64, 3] {
            for y in (floor_y + 1)..top_y {
                for d in -8..=8 {
                    let blk = if (d + y).rem_euclid(5) == 0 {
                        m.brick_cracked
                    } else {
                        m.brick
                    };
                    out.set(Pass::Shell, [ax + div, y, az + d], blk, false);
                    out.set(Pass::Shell, [ax + d, y, az + div], blk, false);
                }
            }
        }
        // 蛇形打通相邻房间门洞，确保每间 3×3 房彼此连通。
        for &(r0, r1) in &[
            (0u8, 1u8),
            (1, 2),
            (2, 5),
            (5, 4),
            (4, 3),
            (3, 6),
            (6, 7),
            (7, 8),
        ] {
            let (x0, z0) = room_center(ax, az, r0);
            let (x1, z1) = room_center(ax, az, r1);
            let (mx, mz) = ((x0 + x1) / 2, (z0 + z1) / 2);
            for y in (floor_y + 1)..=(floor_y + 3).min(top_y - 1) {
                out.set(Pass::Excavate, [mx, y, mz], m.air, true);
                if x0 != x1 {
                    out.set(Pass::Excavate, [mx, y, mz - 1], m.air, true);
                } else {
                    out.set(Pass::Excavate, [mx - 1, y, mz], m.air, true);
                }
            }
        }
        // 到达井口与螺旋阶梯。
        let (acx, acz) = room_center(ax, az, arrival);
        for dz in -1..=1 {
            for dx in -1..=1 {
                out.set(Pass::Excavate, [acx + dx, top_y, acz + dz], m.air, true);
            }
        }
        for y in (floor_y + 1)..top_y {
            let step = (y - floor_y - 1) as usize % SPIRAL.len();
            let (sx, sz) = SPIRAL[step];
            out.set(Pass::Fixtures, [acx + sx, y, acz + sz], m.stair, true);
        }
        // 可开采裂纹暗格 + 分层封门标记。
        if k > 0 {
            let door = m.doors[(k - 1).min(2)];
            out.set(Pass::Shell, [acx + 2, floor_y + 1, acz], door, true);
        }
        // 封存宝箱（靠墙放置，不阻塞通道与楼梯）。
        for r in [chest_a, chest_b] {
            let (cx, cz) = room_center(ax, az, r);
            out.set(
                Pass::Fixtures,
                [cx + 2, floor_y + 1, cz + 2],
                m.sealed_chest,
                true,
            );
        }
        if let Some(ar) = archive_room {
            let (cx, cz) = room_center(ax, az, ar);
            out.set(
                Pass::Fixtures,
                [cx - 2, floor_y + 1, cz - 2],
                m.sealed_archive,
                true,
            );
        }
        if let Some(next) = stair {
            arrival = next;
        }
    }
}
