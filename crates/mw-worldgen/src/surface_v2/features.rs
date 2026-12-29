//! 新增地表群系的跨区块确定性自然结构生成器。
//!
//! 全部结构仅读取 `(seed, x, z)` 与高度源，按统一邻域半径写入当前区块范围内的格子，
//! 确保正序、逆序与多线程生成结果逐格一致。包含：
//! - 暖海珊瑚礁（活/死珊瑚块、珊瑚扇、发光海泡芽）
//! - 红树林（泥泞拱形气根与树冠）
//! - 巨菇（蘑菇菌岛）
//! - 苍白橡树（隐藏于树干内的苍林树心、苍白垂苔）
//! - 三色落叶杨树（红/橙/黄与树干弹跳木耳）
//! - 倒伏枯木

use crate::access::ChunkAccess;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::palette::BlockId;
use crate::surface_v2::blocks::{slot, SurfaceBlocksV2};
use crate::surface_v2::SURFACE_BIOME_VERSION;
use crate::terrain::SEA_LEVEL;
use mw_world::Coord;

/// 珊瑚礁放置盐值。
pub const SALT_CORAL: u32 = 0xF51;
/// 发光海泡芽盐值。
pub const SALT_PICKLE: u32 = 0xF52;
/// 红树林放置盐值。
pub const SALT_MANGROVE: u32 = 0xF54;
/// 巨菇放置盐值。
pub const SALT_GIANT_SHROOM: u32 = 0xF55;
/// 苍白橡树放置盐值。
pub const SALT_PALE_OAK: u32 = 0xF56;
/// 三色秋林杨树放置盐值。
pub const SALT_AUTUMN_POPLAR: u32 = 0xF57;
/// 倒伏枯木放置盐值。
pub const SALT_FALLEN_LOG: u32 = 0xF58;
/// 苍白垂苔垂挂盐值。
pub const SALT_PALE_HANGING_MOSS: u32 = 0xF5B;

/// 跨区块特征最大水平半径（格）。
pub const FEATURE_REACH: Coord = 4;

fn set_if_open(
    chunk: &mut dyn ChunkAccess,
    (x, y, z): (Coord, Coord, Coord),
    open: BlockId,
    block: BlockId,
) {
    if chunk.get(x, y, z) == Some(open) {
        chunk.set(x, y, z, block);
    }
}

/// 在暖海珊瑚礁海底放置分枝珊瑚簇、珊瑚扇与发光海泡芽。
pub fn place_coral_reef(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, base_y, z): (Coord, Coord, Coord),
    h: u64,
) {
    if base_y >= SEA_LEVEL - 2 {
        return;
    }
    let p = ctx.palette;
    let body = if below(h, 5) < 4 {
        bl.get_or(slot::CORAL_LIVE, p)
    } else {
        bl.get_or(slot::CORAL_DEAD, p)
    };
    let fan = bl.get_or(slot::CORAL_FAN, p);
    let pickle = bl.get_or(slot::SEA_LANTERN_BUD, p);
    let tall = (2 + below(h.rotate_left(13), 3) as Coord).min(SEA_LEVEL - 1 - base_y);
    for dy in 1..=tall {
        set_if_open(chunk, (x, base_y + dy, z), p.water, body);
    }
    for (dx, dz) in [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)] {
        let arm_h = (1 + below(h.rotate_left(20 + (dx.abs() + 2 * dz.abs()) as u32), 2) as Coord)
            .min(SEA_LEVEL - 1 - base_y);
        for dy in 1..=arm_h {
            set_if_open(chunk, (x + dx, base_y + dy, z + dz), p.water, body);
        }
        set_if_open(chunk, (x + dx, base_y + arm_h + 1, z + dz), p.water, fan);
    }
    let p_hash = hash2_versioned(SURFACE_BIOME_VERSION, ctx.seed, SALT_PICKLE, x, z);
    let top_block = if below(p_hash, 100) < 60 { pickle } else { fan };
    set_if_open(chunk, (x, base_y + tall + 1, z), p.water, top_block);
}

/// 在红树林沼泽放置带泥泞拱形气根的红树。
pub fn place_mangrove_tree(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, base_y, z): (Coord, Coord, Coord),
    h: u64,
) {
    let p = ctx.palette;
    let root = bl.get_or(slot::MANGROVE_ROOT, p);
    let mud = bl.get_or(slot::MUD_BLOCK, p);
    let (_, leaves) = p.land.wood(crate::land::Species::Rain, (p.log, p.leaves));
    let start_y = base_y + 2;
    let trunk_h = 5 + below(h.rotate_left(17), 3) as Coord;
    // 四向拱形气根扎入泥泞与浅水。
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        chunk.set(x + dx, start_y, z + dz, root);
        chunk.set(x + dx * 2, start_y - 1, z + dz * 2, root);
        for ry in base_y..start_y {
            chunk.set(x + dx * 2, ry, z + dz * 2, root);
        }
        chunk.set(x + dx * 2, base_y - 1, z + dz * 2, mud);
    }
    for y in start_y..=start_y + trunk_h {
        chunk.set(x, y, z, p.log);
    }
    let top = start_y + trunk_h;
    for (dy, r) in [(-1_i64, 3_i64), (0, 3), (1, 2), (2, 1)] {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz <= r * r + 1 {
                    set_if_open(chunk, (x + dx, top + dy, z + dz), p.air, leaves);
                }
            }
        }
    }
}

/// 在蘑菇菌岛放置巨菇。
pub fn place_giant_mushroom(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, base_y, z): (Coord, Coord, Coord),
    h: u64,
) {
    let p = ctx.palette;
    let stem = bl.get_or(slot::GIANT_SHROOM_STEM, p);
    let cap = bl.get_or(slot::GIANT_SHROOM_CAP, p);
    let height = 4 + below(h.rotate_left(15), 4) as Coord;
    for dy in 1..=height {
        set_if_open(chunk, (x, base_y + dy, z), p.air, stem);
    }
    let top = base_y + height;
    for dz in -2_i64..=2 {
        for dx in -2_i64..=2 {
            if dx.abs() == 2 && dz.abs() == 2 {
                continue;
            }
            let dy = if dx.abs() == 2 || dz.abs() == 2 { 0 } else { 1 };
            set_if_open(chunk, (x + dx, top + dy, z + dz), p.air, cap);
        }
    }
}

/// 在苍白林地放置苍白橡树：内藏苍林树心，树冠下挂苍白垂苔。
pub fn place_pale_oak(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, base_y, z): (Coord, Coord, Coord),
    h: u64,
) {
    let p = ctx.palette;
    let log = bl.get_or(slot::LOG_PALE, p);
    let leaves = bl.get_or(slot::LEAVES_PALE, p);
    let heart = bl.get_or(slot::PALE_HEART, p);
    let drape = bl.get_or(slot::PALE_HANGING_MOSS, p);
    let trunk_h = 6 + below(h.rotate_left(19), 3) as Coord;
    let heart_y = base_y + 2;
    // 2×2 苍白树干：第 2 格内侧嵌入苍林树心，并在四周包裹树皮使其完全隐藏于树干内。
    for dy in 1..=trunk_h {
        for dz in 0..=1_i64 {
            for dx in 0..=1_i64 {
                let block = if base_y + dy == heart_y && dx == 0 && dz == 0 {
                    heart
                } else {
                    log
                };
                chunk.set(x + dx, base_y + dy, z + dz, block);
            }
        }
    }
    for (ox, oz) in [(-1_i64, 0_i64), (1, 0), (0, -1), (0, 1)] {
        chunk.set(x + ox, heart_y, z + oz, log);
    }
    let top = base_y + trunk_h;
    for (dy, r) in [(-1_i64, 3_i64), (0, 3), (1, 2), (2, 1)] {
        for dz in -r..=r + 1 {
            for dx in -r..=r + 1 {
                let ex = (-dx).max(dx - 1).max(0);
                let ez = (-dz).max(dz - 1).max(0);
                if ex * ex + ez * ez <= r * r + 1 {
                    set_if_open(chunk, (x + dx, top + dy, z + dz), p.air, leaves);
                }
            }
        }
    }
    // 树冠最低层边缘垂挂苍白垂苔。
    for dz in -2_i64..=3 {
        for dx in -2_i64..=3 {
            let dh = hash2_versioned(
                SURFACE_BIOME_VERSION,
                ctx.seed,
                SALT_PALE_HANGING_MOSS,
                x + dx,
                z + dz,
            );
            if below(dh, 100) < 28 && !((0..=1).contains(&dx) && (0..=1).contains(&dz)) {
                let len = 1 + below(dh.rotate_left(23), 3) as Coord;
                for l in 1..=len {
                    set_if_open(chunk, (x + dx, top - 1 - l, z + dz), p.air, drape);
                }
            }
        }
    }
}

/// 在斑叶秋林放置红/橙/黄三色落叶杨树，并在树干侧面挂弹跳木耳（大小两态）。
pub fn place_autumn_poplar(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, base_y, z): (Coord, Coord, Coord),
    h: u64,
) {
    let p = ctx.palette;
    let leaf_slot = match below(h.rotate_left(9), 3) {
        0 => slot::LEAVES_AUTUMN_RED,
        1 => slot::LEAVES_AUTUMN_ORANGE,
        _ => slot::LEAVES_AUTUMN_YELLOW,
    };
    let leaves = bl.get_or(leaf_slot, p);
    let trunk_h = 7 + below(h.rotate_left(21), 4) as Coord;
    for dy in 1..=trunk_h {
        chunk.set(x, base_y + dy, z, p.log);
    }
    let top = base_y + trunk_h;
    for (dy, r) in [
        (-4_i64, 1_i64),
        (-3, 2),
        (-2, 2),
        (-1, 2),
        (0, 1),
        (1, 1),
        (2, 0),
    ] {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz <= r * r + 1 {
                    set_if_open(chunk, (x + dx, top + dy, z + dz), p.air, leaves);
                }
            }
        }
    }
    // 树干弹性跳台木耳（大小两态交替出现）。
    let side = [(1, 0), (-1, 0), (0, 1), (0, -1)][below(h.rotate_left(37), 4) as usize];
    let fungus = if below(h.rotate_left(43), 2) == 0 {
        bl.get_or(slot::BOUNCE_FUNGUS_SMALL, p)
    } else {
        bl.get_or(slot::BOUNCE_FUNGUS_LARGE, p)
    };
    let fy = base_y + 1 + below(h.rotate_left(49), 3) as Coord;
    set_if_open(chunk, (x + side.0, fy, z + side.1), p.air, fungus);
}

/// 放置倒伏枯木（长 3~5 格，按确定性轴向延伸，避免跨块接缝）。
pub fn place_fallen_log(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, base_y, z): (Coord, Coord, Coord),
    h: u64,
    log_id: BlockId,
) {
    let p = ctx.palette;
    let axis_x = below(h.rotate_left(5), 2) == 0;
    let len = 3 + below(h.rotate_left(14), 3) as Coord;
    for i in 0..len {
        let (bx, bz) = if axis_x { (x + i, z) } else { (x, z + i) };
        let gy = ctx.height.surface(ctx.seed, bx, bz);
        if (gy - base_y).abs() <= 1 && gy > SEA_LEVEL {
            set_if_open(chunk, (bx, gy + 1, bz), p.air, log_id);
            if i == len / 2 && below(h.rotate_left(31), 2) == 0 {
                set_if_open(
                    chunk,
                    (bx, gy + 2, bz),
                    p.air,
                    bl.get_or(slot::LEAF_LITTER, p),
                );
            }
        }
    }
}
