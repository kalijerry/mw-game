//! 出海遭遇规划：按世界种子、64 位海域扇区坐标和离岸距离确定性地生成敌舰。

use super::blueprints;
use crate::authority::terrain::TerrainSnapshot;
use mw_coord::{coord, Coord};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, CHUNK_SIZE};

/// 海域扇区边长（格）。每个扇区至多触发一次遭遇，存进存档避免读档重复生成。
pub(super) const SECTOR_SIZE: Coord = 192;
/// 出生点附近安全半径（格），避免新玩家刚进海边就被炮击。
pub(super) const SAFE_RADIUS: f64 = 160.0;
/// 最多同时存活的敌舰数量（按维度计）。
pub(super) const MAX_ACTIVE: usize = 6;
/// 遭遇检查间隔（游戏时间毫秒）。
pub(super) const CHECK_EVERY_MS: u64 = 2000;
/// 搜寻开阔水面的前向距离（格）。落在 `VEHICLE_RANGE = 192` 内，生成即同步给玩家。
const AHEAD_STEPS: [f64; 3] = [112.0, 128.0, 96.0];
/// 候选海域周边检查空水面的垂直搜索区间。
const WATER_SCAN_DOWN: Coord = 16;
const WATER_SCAN_UP: Coord = 16;

/// 一次确定性遭遇的生成方案。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EncounterPlan {
    pub sector: (Coord, Coord),
    pub seed: u64,
    pub tier: u8,
    pub blueprint: &'static str,
}

/// 坐标所在的海域扇区。
pub(super) fn sector_of(x: Coord, z: Coord) -> (Coord, Coord) {
    (x.div_euclid(SECTOR_SIZE), z.div_euclid(SECTOR_SIZE))
}

/// 确定性哈希（不使用随机源或墙钟）。
pub(super) fn hash_sector(world_seed: u64, sx: Coord, sz: Coord) -> u64 {
    let mut x = world_seed;
    for v in [sx as u64, sz as u64] {
        x = x.wrapping_add(v).wrapping_add(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
    }
    x
}

/// 根据距离和种子判定该海域扇区是否生成敌舰、生成哪一档。
pub(super) fn plan(world_seed: u64, sector: (Coord, Coord), dist: f64) -> Option<EncounterPlan> {
    if !dist.is_finite() || dist < SAFE_RADIUS {
        return None;
    }
    let h = hash_sector(world_seed, sector.0, sector.1);
    if h % 100 >= 60 {
        return None;
    }
    let tier = if dist < 400.0 {
        0
    } else if dist < 900.0 {
        1
    } else {
        2
    };
    Some(EncounterPlan {
        sector,
        seed: h,
        tier,
        blueprint: blueprints::for_tier(tier),
    })
}

/// 沿玩家航向找一块已载入、足够放进敌舰的开阔水面原点 `[x, water_y, z]`。
pub(super) fn find_open_water(
    terrain: &TerrainSnapshot,
    blocks: &impl BlockRegistry,
    from: [f64; 3],
    ahead: [f64; 3],
    half_x: i32,
    half_z: i32,
) -> Option<[Coord; 3]> {
    let len = ahead[0].hypot(ahead[2]);
    let dir = if len > 1e-3 {
        [ahead[0] / len, ahead[2] / len]
    } else {
        [0.0, -1.0]
    };
    let water_id = blocks.lookup("base:water")?;
    let margin = half_x.max(half_z) + 2;
    let base_y = from[1].floor() as Coord;
    for dist in AHEAD_STEPS {
        let cx = (from[0] + dir[0] * dist).floor() as Coord;
        let cz = (from[2] + dir[1] * dist).floor() as Coord;
        let Some(water_y) = surface_water_y(terrain, blocks, water_id, cx, cz, base_y) else {
            continue;
        };
        if footprint_clear(terrain, blocks, water_id, cx, water_y, cz, margin) {
            return Some([cx, water_y, cz]);
        }
    }
    None
}

fn block_at(terrain: &TerrainSnapshot, pos: BlockPos) -> Option<BlockId> {
    Some(terrain.chunks.get(&pos.chunk())?.get(pos.local()))
}

fn surface_water_y(
    terrain: &TerrainSnapshot,
    blocks: &impl BlockRegistry,
    water_id: BlockId,
    x: Coord,
    z: Coord,
    near_y: Coord,
) -> Option<Coord> {
    for dy in (-WATER_SCAN_DOWN..=WATER_SCAN_UP).rev() {
        let y = near_y + dy;
        let cur = block_at(terrain, BlockPos::new(x, y, z))?;
        let above = block_at(terrain, BlockPos::new(x, y + 1, z))?;
        if cur == water_id && !blocks.is_solid(above) && above != water_id {
            return Some(y);
        }
    }
    None
}

fn footprint_clear(
    terrain: &TerrainSnapshot,
    blocks: &impl BlockRegistry,
    water_id: BlockId,
    cx: Coord,
    water_y: Coord,
    cz: Coord,
    margin: i32,
) -> bool {
    let step = margin.clamp(2, 4);
    let mut xs = vec![cx - coord(margin), cx, cx + coord(margin)];
    let mut zs = vec![cz - coord(margin), cz, cz + coord(margin)];
    let mut d = -margin + step;
    while d < margin {
        xs.push(cx + coord(d));
        zs.push(cz + coord(d));
        d += step;
    }
    for &x in &xs {
        for &z in &zs {
            let chunk = ChunkPos::new(
                x.div_euclid(coord(CHUNK_SIZE)),
                water_y.div_euclid(coord(CHUNK_SIZE)),
                z.div_euclid(coord(CHUNK_SIZE)),
            );
            if !terrain.chunks.contains_key(&chunk) {
                return false;
            }
            for dy in -3..=0 {
                if block_at(terrain, BlockPos::new(x, water_y + dy, z)) != Some(water_id) {
                    return false;
                }
            }
            for dy in 1..=3 {
                let Some(b) = block_at(terrain, BlockPos::new(x, water_y + dy, z)) else {
                    return false;
                };
                if blocks.is_solid(b) || b == water_id {
                    return false;
                }
            }
        }
    }
    true
}

/// 根据对手相对方位挑选最接近的直角朝向（0 北 / 1 东 / 2 南 / 3 西）。
pub(super) fn heading_toward(from: [Coord; 3], target: [f64; 3]) -> u8 {
    let dx = target[0] - from[0] as f64;
    let dz = target[2] - from[2] as f64;
    if dx.abs() > dz.abs() {
        if dx >= 0.0 {
            1
        } else {
            3
        }
    } else if dz >= 0.0 {
        2
    } else {
        0
    }
}
