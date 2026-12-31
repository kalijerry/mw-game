//! 樱紫花林树与倒伏枯木的跨区块确定性自然结构生成。
//!
//! 从 [`crate::surface_v2::features`] 拆出以保持单文件精简。
//! 全部读写均严格控制在 `FEATURE_REACH`（4 格）水平半径内，保证跨区块一致。

use crate::access::ChunkAccess;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::land::Species;
use crate::palette::BlockId;
use crate::surface_v2::blocks::{slot, SurfaceBlocksV2};
use crate::surface_v2::SURFACE_BIOME_VERSION;
use crate::terrain::SEA_LEVEL;
use mw_world::Coord;

/// 倒伏枯木放置盐值。
pub const SALT_FALLEN_LOG: u32 = 0xF58;
/// 樱紫花林树放置盐值。
pub const SALT_BLOSSOM_TREE: u32 = 0xF5C;
/// 樱紫花林树下飘落花瓣毯盐值。
pub const SALT_BLOSSOM_PETAL: u32 = 0xF5D;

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

/// 在樱紫花林放置轻度斜冠的樱紫花树，并在树冠投影下点缀落瓣毯。
pub fn place_blossom_tree(
    ctx: &GenCtx,
    bl: &SurfaceBlocksV2,
    chunk: &mut dyn ChunkAccess,
    (x, base_y, z): (Coord, Coord, Coord),
    h: u64,
) {
    let p = ctx.palette;
    let log = p.land.wood(Species::Birch, (p.log, p.leaves)).0;
    let leaves = bl.get_or(slot::LEAVES_BLOSSOM, p);
    let petal = bl.get_or(slot::PETAL_CARPET, p);

    let trunk_h = 4 + below(h.rotate_left(13), 3) as Coord;
    // 冠心偏移 ±1 叠加最大半径 3，总水平半径 <= 4，严格落在 FEATURE_REACH 内。
    let lean_x = below(h.rotate_left(23), 3) as Coord - 1;
    let lean_z = below(h.rotate_left(31), 3) as Coord - 1;

    for dy in 1..=trunk_h {
        chunk.set(x, base_y + dy, z, log);
    }

    let top = base_y + trunk_h;
    let (cx, cz) = (x + lean_x, z + lean_z);
    for (dy, r) in [(-1_i64, 3_i64), (0, 3), (1, 2), (2, 1)] {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz <= r * r + 1 {
                    set_if_open(chunk, (cx + dx, top + dy, cz + dz), p.air, leaves);
                }
            }
        }
    }

    for dz in -3_i64..=3 {
        for dx in -3_i64..=3 {
            if dx * dx + dz * dz > 10 {
                continue;
            }
            let (px, pz) = (x + dx, z + dz);
            let ph = hash2_versioned(SURFACE_BIOME_VERSION, ctx.seed, SALT_BLOSSOM_PETAL, px, pz);
            if below(ph, 100) >= 35 {
                continue;
            }
            let gy = ctx.height.surface(ctx.seed, px, pz);
            if gy > SEA_LEVEL && (gy - base_y).abs() <= 2 {
                set_if_open(chunk, (px, gy + 1, pz), p.air, petal);
            }
        }
    }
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
