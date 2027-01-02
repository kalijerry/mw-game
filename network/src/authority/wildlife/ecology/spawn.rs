//! 纯底座生态的自然刷怪光照/地表采样与 24/32/128 格退场判定。
//! 不依赖 `combat` 或 `husbandry` 可选特性，使用 64 位 [`Coord`] 与固定哈希。

use super::super::base_ecology::{can_spawn_mob_spec, mix64, NIGHT_MOBS, PASSIVE_ANIMALS};
use super::rules::{
    despawn_decision, is_base_night_mob, is_base_passive_animal, should_soft_despawn,
    spawn_distance_ok, DespawnDecision, DESPAWN_HARD_DIST_MM, MAX_BASE_NIGHT_MOBS,
    MAX_BASE_PASSIVE_ANIMALS, SPAWN_MIN_DIST_MM,
};
use crate::authority::block_table::reference;
use crate::authority::terrain::TerrainSnapshot;
use crate::authority::wildlife::Wildlife;
use mw_coord::Coord;
use mw_runtime::Residency;
use mw_world::sim_range::SimRange;
use mw_world::{shift, BlockId, BlockPos, BlockRegistry, Coord as WCoord, AIR};

const SKY_SCAN: i32 = 48;
const GLOW_RADIUS: i32 = 7;
const CANDIDATE_TRIES: u64 = 12;
const PASSIVE_MIN_SKY_LIGHT: u8 = 9;
const SURFACE_SCAN: i32 = 16;

/// 供纯底座刷怪与视线判定的方块轻量属性。
#[derive(Clone, Copy, Default)]
pub(in crate::authority) struct CellFlags {
    pub solid: bool,
    pub opaque: bool,
    pub liquid: bool,
    pub grass_or_dirt: bool,
    pub emission: u8,
}

/// 按存档方块名构建纯底座轻量属性表。
pub(super) fn build_cell_flags(names: &[String]) -> Vec<CellFlags> {
    let Ok(ref_reg) = reference() else {
        return names
            .iter()
            .enumerate()
            .map(|(i, n)| CellFlags {
                solid: i != AIR.0 as usize,
                opaque: i != AIR.0 as usize,
                grass_or_dirt: matches!(n.as_str(), "base:grass" | "base:dirt"),
                ..CellFlags::default()
            })
            .collect();
    };
    names
        .iter()
        .enumerate()
        .map(|(i, name)| match ref_reg.lookup(name) {
            Some(id) => CellFlags {
                solid: i != AIR.0 as usize && ref_reg.is_solid(id),
                opaque: ref_reg.is_opaque(id),
                liquid: ref_reg.is_liquid(id),
                grass_or_dirt: matches!(name.as_str(), "base:grass" | "base:dirt"),
                emission: ref_reg.emission(id),
            },
            None => CellFlags {
                solid: i != AIR.0 as usize,
                opaque: i != AIR.0 as usize,
                grass_or_dirt: matches!(name.as_str(), "base:grass" | "base:dirt"),
                ..CellFlags::default()
            },
        })
        .collect()
}

pub(super) fn flags_at(
    terrain: &TerrainSnapshot,
    flags: &[CellFlags],
    p: [WCoord; 3],
) -> Option<CellFlags> {
    let pos = BlockPos::new(p[0], p[1], p[2]);
    let id: BlockId = terrain.chunks.get(&pos.chunk())?.get(pos.local());
    Some(flags.get(id.0 as usize).copied().unwrap_or_default())
}

/// 估算 `(天空光, 方块光)`：露天取 `15 - sky_penalty`，否则天空光 0。
pub(super) fn light_at(
    terrain: &TerrainSnapshot,
    flags: &[CellFlags],
    p: [WCoord; 3],
    sky_penalty: u8,
) -> (u8, u8) {
    let mut open_sky = true;
    for dy in 1..=SKY_SCAN {
        match flags_at(terrain, flags, shift(p, [0, dy, 0])) {
            Some(f) if f.opaque => {
                open_sky = false;
                break;
            }
            Some(_) => {}
            None => break,
        }
    }
    let sky = if open_sky {
        15u8.saturating_sub(sky_penalty)
    } else {
        0
    };
    let mut block = 0u8;
    for dx in -GLOW_RADIUS..=GLOW_RADIUS {
        for dy in -GLOW_RADIUS..=GLOW_RADIUS {
            for dz in -GLOW_RADIUS..=GLOW_RADIUS {
                let dist = (dx.abs() + dy.abs() + dz.abs()) as u8;
                if dist >= 15 {
                    continue;
                }
                if let Some(f) = flags_at(terrain, flags, shift(p, [dx, dy, dz])) {
                    block = block.max(f.emission.saturating_sub(dist));
                }
            }
        }
    }
    (sky, block)
}

/// 检查两格之间是否存在阻挡视线的实心不透明方块（用于远程射手）。
pub(super) fn has_line_of_sight(
    terrain: &TerrainSnapshot,
    flags: &[CellFlags],
    from_mm: [Coord; 3],
    to_mm: [Coord; 3],
) -> bool {
    let steps = 16i128;
    for i in 1..steps {
        let p = [
            (i128::from(from_mm[0]) + (i128::from(to_mm[0]) - i128::from(from_mm[0])) * i / steps)
                as Coord,
            (i128::from(from_mm[1]) + (i128::from(to_mm[1]) - i128::from(from_mm[1])) * i / steps)
                as Coord,
            (i128::from(from_mm[2]) + (i128::from(to_mm[2]) - i128::from(from_mm[2])) * i / steps)
                as Coord,
        ]
        .map(|v| v.div_euclid(1_000));
        if flags_at(terrain, flags, p).is_some_and(|f| f.solid && f.opaque && !f.liquid) {
            return false;
        }
    }
    true
}

/// 收集需要退场的纯底座生物编号；和平模式立即清理全部纯底座夜间敌怪。
pub(super) fn collect_despawns(
    wildlife: &Wildlife,
    players_mm: &[[Coord; 3]],
    peaceful: bool,
    now_ms: u64,
    seed: u64,
) -> Vec<u64> {
    let eco = wildlife.ecology();
    let mut out = Vec::new();
    for (id, kind, pos_mm) in wildlife.active_actors_all() {
        let night = is_base_night_mob(&kind);
        if !night && !is_base_passive_animal(&kind) {
            continue;
        }
        if peaceful && night {
            out.push(id);
            continue;
        }
        let persistent = wildlife
            .actor_record(id)
            .is_some_and(|r| r.residency == Residency::Persistent);
        let protected = persistent || eco.is_protected(id);
        match despawn_decision(pos_mm, players_mm, protected) {
            DespawnDecision::Keep => {}
            DespawnDecision::HardDespawn => out.push(id),
            DespawnDecision::SoftRoll => {
                let last_near = eco.records.get(&id).map_or(now_ms, |r| r.last_seen_near_ms);
                if should_soft_despawn(seed, id, now_ms, now_ms.saturating_sub(last_near)) {
                    out.push(id);
                }
            }
        }
    }
    out
}

/// 按刷新球、光照 0（敌怪）或昼间亮草地（被动动物）尝试生成至多一只纯底座生物。
pub(super) struct SpawnArgs<'a> {
    pub terrain: &'a TerrainSnapshot,
    pub flags: &'a [CellFlags],
    pub players_mm: &'a [[Coord; 3]],
    pub sim: Option<&'a SimRange>,
    pub sky_penalty: u8,
    pub is_night: bool,
    pub peaceful: bool,
    pub spawn_night: bool,
    pub spawn_passive: bool,
    pub now_ms: u64,
    pub seed: u64,
}

fn find_ground(
    terrain: &TerrainSnapshot,
    flags: &[CellFlags],
    x: Coord,
    base_y: Coord,
    z: Coord,
) -> Option<(Coord, CellFlags)> {
    for dy in -SURFACE_SCAN..=SURFACE_SCAN {
        let y = base_y.saturating_add(Coord::from(dy));
        let Some(floor) = flags_at(terrain, flags, [x, y.saturating_sub(1), z]) else {
            continue;
        };
        let Some(feet) = flags_at(terrain, flags, [x, y, z]) else {
            continue;
        };
        let Some(head) = flags_at(terrain, flags, [x, y.saturating_add(1), z]) else {
            continue;
        };
        if floor.solid
            && !floor.liquid
            && !feet.solid
            && !feet.liquid
            && !head.solid
            && !head.liquid
        {
            return Some((y, floor));
        }
    }
    None
}

pub(super) fn try_spawn_one(wildlife: &mut Wildlife, args: SpawnArgs<'_>) -> Option<u64> {
    if args.players_mm.is_empty() {
        return None;
    }
    let night_count = wildlife
        .active_actors_all()
        .into_iter()
        .filter(|(_, k, _)| is_base_night_mob(k))
        .count();
    let passive_count = wildlife
        .active_actors_all()
        .into_iter()
        .filter(|(_, k, _)| is_base_passive_animal(k))
        .count();
    let counter = wildlife.ecology().spawn_counter;
    wildlife.ecology_mut().spawn_counter = counter.wrapping_add(1);
    let anchor = args.players_mm[(counter as usize) % args.players_mm.len()];
    let want_night = args.spawn_night && !args.peaceful && night_count < MAX_BASE_NIGHT_MOBS;
    let want_passive =
        args.spawn_passive && !args.is_night && passive_count < MAX_BASE_PASSIVE_ANIMALS;
    if !want_night && !want_passive {
        return None;
    }
    let span = (DESPAWN_HARD_DIST_MM.min(96_000) - SPAWN_MIN_DIST_MM) as u64;
    for attempt in 0..CANDIDATE_TRIES {
        let h = mix64(
            args.seed
                ^ counter.wrapping_mul(0x517c_c1b7_2722_0a95)
                ^ attempt.wrapping_mul(0x9e37_79b9_7f4a_7c15),
        );
        let dist = SPAWN_MIN_DIST_MM + (h % span.max(1)) as Coord;
        let angle_idx = (mix64(h ^ 1) % 64) as i64;
        let dx_blocks =
            (dist / 1_000) * (if angle_idx & 1 == 0 { 1 } else { -1 }) * (angle_idx % 7 + 1) / 7;
        let dz_blocks =
            (dist / 1_000) * (if angle_idx & 2 == 0 { 1 } else { -1 }) * ((6 - angle_idx % 7) + 1)
                / 7;
        let x = anchor[0].div_euclid(1_000).saturating_add(dx_blocks);
        let z = anchor[2].div_euclid(1_000).saturating_add(dz_blocks);
        let Some((y, floor)) =
            find_ground(args.terrain, args.flags, x, anchor[1].div_euclid(1_000), z)
        else {
            continue;
        };
        let pos_mm = [x * 1_000 + 500, y * 1_000, z * 1_000 + 500];
        if !spawn_distance_ok(pos_mm, args.players_mm) {
            continue;
        }
        let chunk = BlockPos::new(x, y, z).chunk();
        if !wildlife.is_loaded(chunk) || args.sim.is_some_and(|r| !r.contains(chunk)) {
            continue;
        }
        let (sky, block) = light_at(args.terrain, args.flags, [x, y, z], args.sky_penalty);
        if want_night {
            let spec = &NIGHT_MOBS[(mix64(h ^ 2) as usize) % NIGHT_MOBS.len()];
            if can_spawn_mob_spec(spec, sky, block, args.peaceful) {
                let clear = wildlife.canopy_allows(args.terrain, [x, y, z], counter);
                clear.then_some(())?;
                let id = wildlife.spawn_with(spec.kind, pos_mm, Residency::Ephemeral)?;
                wildlife.ecology_mut().adopt(id, spec.kind, args.now_ms);
                return Some(id);
            }
        }
        if want_passive && floor.grass_or_dirt && sky >= PASSIVE_MIN_SKY_LIGHT {
            let spec = &PASSIVE_ANIMALS[(mix64(h ^ 3) as usize) % PASSIVE_ANIMALS.len()];
            let id = wildlife.spawn_with(spec.kind, pos_mm, Residency::Persistent)?;
            let eco = wildlife.ecology_mut();
            eco.adopt(id, spec.kind, args.now_ms);
            eco.init_spawned(id, spec.kind, args.seed, args.now_ms);
            return Some(id);
        }
    }
    None
}
