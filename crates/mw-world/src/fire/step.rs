//! 火焰步进规则：蔓延至可燃邻格、燃尽、降雨扑灭非永久焰与熔岩引燃。

use super::{
    best_ignition, block_flammability, has_flammable_neighbor, ignition_block, is_permanent_fire,
    is_sky_exposed, FireStepCtx, FIRE_BLOCK, SOUL_FIRE_BLOCK,
};
use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::fluid_def::FluidClass;
use crate::precipitation::Precipitation;
use crate::world::BlockAccess;
use mw_coord::{coord, hash_bits, Coord};
use std::collections::BTreeMap;

/// 执行第 `step` 步火焰规则：降雨扑灭非永久焰、蔓延至可燃邻格、燃尽及熔岩引燃。
pub fn fire_step(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    ctx: FireStepCtx,
    rain_at: impl Fn(Coord, Coord) -> Precipitation,
) -> Vec<(BlockPos, BlockId)> {
    if !ctx.do_fire_tick {
        return Vec::new();
    }
    let fire_id = reg.lookup(FIRE_BLOCK);
    let soul_id = reg.lookup(SOUL_FIRE_BLOCK);
    if fire_id.is_none() && soul_id.is_none() {
        return Vec::new();
    }
    let mut out: BTreeMap<BlockPos, BlockId> = BTreeMap::new();
    for (x, z, low, high) in sample_columns(seed, step, chunks, super::PERIOD, super::BATCH) {
        let rain_here = ctx.raining && rain_at(x, z) == Precipitation::Rain;
        for y in low..high {
            let pos = BlockPos::new(x, y, z);
            let Some(id) = world.block(pos) else {
                continue;
            };
            if Some(id) == fire_id || Some(id) == soul_id {
                let c = CellStep {
                    seed,
                    step,
                    rain_here,
                    high,
                };
                step_existing_fire(world, reg, pos, c, &mut out);
            } else if reg.fluid_class(id) == Some(FluidClass::Lava) {
                step_lava_ignite(world, reg, seed, step, pos, &mut out);
            }
        }
    }
    out.into_iter().collect()
}

struct CellStep {
    seed: u64,
    step: u64,
    rain_here: bool,
    high: Coord,
}

fn step_existing_fire(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    c: CellStep,
    out: &mut BTreeMap<BlockPos, BlockId>,
) {
    if is_permanent_fire(world, reg, pos) {
        return;
    }
    let is_soul = world
        .block(pos)
        .and_then(|b| reg.def(b))
        .is_some_and(|d| d.name == SOUL_FIRE_BLOCK);
    let under_solid = world
        .block(pos.neighbor(Face::NegY))
        .is_some_and(|b| reg.is_solid(b));
    let has_fuel = has_flammable_neighbor(world, reg, pos);
    if is_soul && !under_solid {
        out.insert(pos, AIR);
        return;
    }
    if c.rain_here && is_sky_exposed(world, reg, pos, c.high) {
        out.insert(pos, AIR);
        return;
    }
    if !under_solid && !has_fuel {
        out.insert(pos, AIR);
        return;
    }
    let h = cell_hash(c.seed, c.step, pos);
    for (i, face) in Face::ALL.iter().enumerate() {
        let nb = pos.neighbor(*face);
        if world.block(nb) == Some(AIR) && has_flammable_neighbor(world, reg, nb) {
            let roll = mix(h ^ (i as u64).wrapping_add(11)) % 100;
            if roll < u64::from(best_ignition(world, reg, nb)) {
                if let Some(fire) = ignition_block(world, reg, nb) {
                    out.entry(nb).or_insert(fire);
                }
            }
        }
    }
    for (i, face) in Face::ALL.iter().enumerate() {
        let nb = pos.neighbor(*face);
        if let Some(flam) = block_flammability(world, reg, nb) {
            let roll = mix(h ^ (i as u64).wrapping_add(37)) % 100;
            if roll < u64::from(flam.burn) {
                out.insert(nb, AIR);
            }
        }
    }
    if !has_fuel && mix(h ^ 91) % 4 == 0 {
        out.entry(pos).or_insert(AIR);
    }
}

fn step_lava_ignite(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    pos: BlockPos,
    out: &mut BTreeMap<BlockPos, BlockId>,
) {
    let Some(fire) = reg.lookup(FIRE_BLOCK) else {
        return;
    };
    let h = cell_hash(seed, step, pos);
    let above = pos.neighbor(Face::PosY);
    if world.block(above) == Some(AIR)
        && has_flammable_neighbor(world, reg, above)
        && mix(h ^ 53) % 100 < u64::from(best_ignition(world, reg, above))
    {
        out.entry(above).or_insert(fire);
    }
}

pub(crate) fn sample_columns(
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    period: u64,
    batch: u64,
) -> Vec<(Coord, Coord, Coord, Coord)> {
    let mut columns: BTreeMap<(Coord, Coord), (Coord, Coord)> = BTreeMap::new();
    for c in chunks {
        let span = columns.entry((c.x, c.z)).or_insert((c.y, c.y));
        *span = (span.0.min(c.y), span.1.max(c.y));
    }
    let size = coord(CHUNK_SIZE);
    let mut out = Vec::new();
    for ((cx, cz), (low, high)) in columns {
        let col = mix(seed ^ mix(u64::from(hash_bits(cx)) << 32 | u64::from(hash_bits(cz))));
        if col.wrapping_add(step) % period != 0 {
            continue;
        }
        for draw in 0..batch {
            let h = mix(col ^ mix(step * batch + draw));
            let x = cx * size + (h % size as u64) as Coord;
            let z = cz * size + ((h >> 32) % size as u64) as Coord;
            out.push((x, z, low * size, (high + 1) * size));
        }
    }
    out
}

fn cell_hash(seed: u64, step: u64, pos: BlockPos) -> u64 {
    let px = u64::from(hash_bits(pos.x)) << 32;
    let pz = u64::from(hash_bits(pos.z));
    let py = u64::from(hash_bits(pos.y));
    mix(seed ^ mix(step) ^ mix(px | pz) ^ mix(py))
}

pub(crate) fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
