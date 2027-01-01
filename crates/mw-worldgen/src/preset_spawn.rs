//! 自定义世界预设（放大化、大群系、单一群系等）的出生点搜索。
//!
//! 默认 [`crate::find_spawn`] 面向标准地形的平坦地块与资源圈约束；放大化等预设起伏更大、
//! 气候格距更宽或全图单一生态，这里按严格到宽松三级回退，并在真实生成区块上复核落脚地面与净空。

use crate::generator::WorldGen;
use crate::palette::Palette;
use crate::spawn::{candidates, find_spawn, Reject, Spawn, SpawnFailure, SpawnPreset};
use crate::terrain::SEA_LEVEL;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, AIR};
use std::collections::HashMap;
use std::sync::LazyLock;

static GROUND: LazyLock<Result<Registry, String>> = LazyLock::new(|| {
    let mut reg = Registry::new();
    Palette::register(&mut reg)?;
    Ok(reg)
});

const PROBE_OFFSETS: [(Coord, Coord); 5] = [(0, 0), (4, 0), (-4, 0), (0, 4), (0, -4)];

fn is_solid_ground(reg: &Registry, id: BlockId) -> bool {
    id != AIR && reg.def(id).is_none_or(|d| d.solid && !d.liquid)
}

fn is_preferred_ground(reg: &Registry, palette: &Palette, id: BlockId) -> bool {
    is_solid_ground(reg, id) && !palette.is_tree(id)
}

struct ChunkCache<'a> {
    wg: &'a WorldGen,
    chunks: HashMap<ChunkPos, Chunk>,
}

impl<'a> ChunkCache<'a> {
    fn new(wg: &'a WorldGen) -> Self {
        Self {
            wg,
            chunks: HashMap::new(),
        }
    }

    fn block(&mut self, x: Coord, y: Coord, z: Coord) -> BlockId {
        let pos = BlockPos::new(x, y, z);
        let wg = self.wg;
        self.chunks
            .entry(pos.chunk())
            .or_insert_with(|| wg.chunk(pos.chunk()))
            .get(pos.local())
    }

    fn has_headroom(&mut self, x: Coord, floor_y: Coord, z: Coord, min_air: Coord) -> bool {
        (1..=min_air).all(|d| self.block(x, floor_y.saturating_add(d), z) == self.wg.palette.air)
    }
}

fn verified_spawn(wg: &WorldGen, reg: &Registry, spawn: Spawn) -> Option<Spawn> {
    let mut cache = ChunkCache::new(wg);
    let floor_y = spawn.y.saturating_sub(1);
    let ground = cache.block(spawn.x, floor_y, spawn.z);
    (is_preferred_ground(reg, &wg.palette, ground)
        && cache.has_headroom(spawn.x, floor_y, spawn.z, 2))
    .then_some(spawn)
}

fn find_verified_tier(wg: &WorldGen, reg: &Registry, preset: &SpawnPreset) -> Option<Spawn> {
    let candidate = find_spawn(wg, preset).ok()?;
    verified_spawn(wg, reg, candidate)
}

fn search_surface_pass(
    cache: &mut ChunkCache<'_>,
    reg: &Registry,
    list: &[(usize, (Coord, Coord))],
    min_surface_y: Coord,
    min_air: Coord,
) -> Option<Spawn> {
    let wg = cache.wg;
    for &(idx, (cx, cz)) in list {
        for (ox, oz) in PROBE_OFFSETS {
            let (x, z) = (cx.saturating_add(ox), cz.saturating_add(oz));
            let y = wg.height.surface(wg.seed, x, z);
            if y < min_surface_y {
                continue;
            }
            let ground = cache.block(x, y, z);
            if is_preferred_ground(reg, &wg.palette, ground) && cache.has_headroom(x, y, z, min_air)
            {
                return Some(Spawn {
                    index: idx,
                    candidate: (cx, cz),
                    x,
                    y: y.saturating_add(1),
                    z,
                });
            }
        }
    }
    None
}

fn search_column_fallback(
    cache: &mut ChunkCache<'_>,
    reg: &Registry,
    list: &[(usize, (Coord, Coord))],
) -> Option<Spawn> {
    let wg = cache.wg;
    for &(idx, (cx, cz)) in list {
        let top = wg
            .height
            .surface(wg.seed, cx, cz)
            .saturating_add(8)
            .clamp(1, 252);
        for y in (1..=top).rev() {
            let ground = cache.block(cx, y, cz);
            if is_solid_ground(reg, ground) && cache.has_headroom(cx, y, cz, 2) {
                return Some(Spawn {
                    index: idx,
                    candidate: (cx, cz),
                    x: cx,
                    y: y.saturating_add(1),
                    z: cz,
                });
            }
        }
    }
    None
}

/// 为自定义世界预设确定性搜索位于真实实心地表、且头顶至少留有 2 格空气净空的出生点。
///
/// 先尝试默认标准搜索，再放宽坡度与地块尺寸，最后在真实生成区块上按
/// “干地 3 格净空 → 林地/岸边 2 格净空 → 出生列垂向扫描”三级兜底。
pub fn find_preset_spawn(wg: &WorldGen) -> Result<Spawn, SpawnFailure> {
    let reg = GROUND.as_ref().map_err(|_| SpawnFailure {
        candidates: 0,
        reasons: Vec::new(),
    })?;

    if let Some(map) = wg.height.mountains() {
        let mut cache = ChunkCache::new(wg);
        if let Some([cx, _, cz]) = map.atlas.spawn_candidate() {
            for radius in 0..=8 {
                for dx in -radius..=radius {
                    for (x, z) in [
                        (cx + dx, cz + radius),
                        (cx - dx, cz - radius),
                        (cx + radius, cz + dx),
                        (cx - radius, cz - dx),
                    ] {
                        let c = map.sample(x, z);
                        let gentle = PROBE_OFFSETS.iter().all(|(a, b)| {
                            let n = map.sample(x + a / 2, z + b / 2);
                            n.level == n.bed && n.bed.abs_diff(c.bed) <= 1
                        });
                        if gentle
                            && is_preferred_ground(reg, &wg.palette, cache.block(x, c.bed, z))
                            && cache.has_headroom(x, c.bed, z, 2)
                        {
                            return Ok(Spawn {
                                index: 0,
                                candidate: (cx, cz),
                                x,
                                y: c.bed + 1,
                                z,
                            });
                        }
                    }
                }
            }
        }
        return Err(SpawnFailure {
            candidates: 1,
            reasons: vec![(0, Reject::NoStandableCell)],
        });
    }

    // 第一级：尽量沿用默认平坦地块与水体/露头要求。
    let standard = SpawnPreset {
        rings: 2,
        ..SpawnPreset::default()
    };
    if let Some(spawn) = find_verified_tier(wg, reg, &standard) {
        return Ok(spawn);
    }

    // 第二级：适配放大化与大群系等坡度更陡的地形。
    let relaxed = SpawnPreset {
        patch: 16,
        patch_radius: 64,
        flat_tolerance: 8,
        rings: 2,
        ..SpawnPreset::default()
    };
    if let Some(spawn) = find_verified_tier(wg, reg, &relaxed) {
        return Ok(spawn);
    }

    // 第三级：在真实区块上确定性搜索，优先宜居生态且保留原候选序号。
    let fallback = SpawnPreset {
        spacing: 16,
        rings: 8,
        ..SpawnPreset::default()
    };
    let mut list: Vec<(usize, (Coord, Coord))> =
        candidates(&fallback).into_iter().enumerate().collect();
    list.sort_by_key(|(_, c)| !wg.climate.biome(wg.seed, c.0, c.1).habitable());

    let mut cache = ChunkCache::new(wg);
    if let Some(spawn) = search_surface_pass(&mut cache, reg, &list, SEA_LEVEL + 1, 3) {
        return Ok(spawn);
    }
    if let Some(spawn) = search_surface_pass(&mut cache, reg, &list, SEA_LEVEL, 2) {
        return Ok(spawn);
    }
    if let Some(spawn) = search_column_fallback(&mut cache, reg, &list) {
        return Ok(spawn);
    }

    let reasons = list
        .iter()
        .map(|&(idx, _)| (idx, Reject::NoStandableCell))
        .collect();
    Err(SpawnFailure {
        candidates: list.len(),
        reasons,
    })
}
