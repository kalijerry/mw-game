//! 高山矿袋与洞穴植被。相对埋深决定山腹特征，绝对水位决定深部特征。

use crate::access::{ChunkAccess, SIZE};
use crate::caves::CaveStage;
use crate::climate::Biome;
use crate::decor::Flora;
use crate::hash::{below, hash2, hash3};
use crate::GenCtx;
use mw_world::{BlockId, Coord};

const PITCH: Coord = 32;
const REACH: Coord = 3;

// 浅层提供铁铜煤锡，山腹的伴生矿种更丰富。保留原有深部矿床、矿根与露头。
pub(crate) fn deposits(ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
    let Some(map) = ctx.height.mountains() else {
        return;
    };
    let (ox, oy, oz) = chunk.origin();
    if oy.saturating_add(SIZE) <= map.sea - 40 {
        return;
    }
    let cells = |v: Coord| {
        v.saturating_sub(REACH).div_euclid(PITCH)
            ..=v.saturating_add(SIZE - 1 + REACH).div_euclid(PITCH)
    };
    for j in cells(oz) {
        for i in cells(ox) {
            for layer in 0..2 {
                let h = hash2(ctx.seed, 0x3508 + layer, i, j);
                let offset = |h| below(h, PITCH as u64) as Coord;
                let x = i * PITCH + offset(h);
                let z = j * PITCH + offset(h.rotate_left(17));
                if x.abs_diff(ox.saturating_add(SIZE / 2)) > (SIZE / 2 + REACH) as u64
                    || z.abs_diff(oz.saturating_add(SIZE / 2)) > (SIZE / 2 + REACH) as u64
                {
                    continue;
                }
                let bed = ctx.height.surface(ctx.seed, x, z);
                if bed < map.sea + 32 {
                    continue;
                }
                let (depth, count) = if layer == 0 {
                    (8 + below(h.rotate_left(32), 10), 4)
                } else {
                    (32 + below(h.rotate_left(32), 34), 8)
                };
                let y = bed - depth as Coord;
                if y + 2 < oy || y - 2 >= oy.saturating_add(SIZE) {
                    continue;
                }
                let kind = below(h.rotate_left(47), count) as usize;
                pocket(ctx, chunk, [x, y, z], ctx.palette.ore[kind]);
            }
        }
    }
}

fn pocket(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, [x, y, z]: [Coord; 3], ore: BlockId) {
    for dz in -REACH..=REACH {
        for dx in -REACH..=REACH {
            let (Some(ax), Some(az)) = (x.checked_add(dx), z.checked_add(dz)) else {
                continue;
            };
            for dy in -2..=2 {
                let d = dx * dx + dz * dz + 2 * dy * dy;
                let ay = y + dy;
                if d > 9
                    || !chunk
                        .get(ax, ay, az)
                        .is_some_and(|b| ctx.palette.is_rock(b))
                {
                    continue;
                }
                if (d <= 2 || below(hash3(ctx.seed, 0x350a, ax, ay, az), 14) >= d as u64)
                    && ay <= ctx.height.surface(ctx.seed, ax, az) - 2
                {
                    chunk.set(ax, ay, az, ore);
                }
            }
        }
    }
}

// 只向原有隧道的可站立岩面播种。山腹冰花、湿洞发光蕨、深部孢子分带。
pub(crate) fn caves(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, cave: &CaveStage) {
    let Some(map) = ctx.height.mountains() else {
        return;
    };
    let (ox, oy, oz) = chunk.origin();
    if oy.saturating_add(SIZE) <= 3
        || ctx
            .height
            .surface_bounds(ctx.seed, ox, oz)
            .is_some_and(|(_, hi)| oy > hi - 4)
    {
        return;
    }
    let p = ctx.palette;
    for dz in 0..SIZE {
        for dx in 0..SIZE {
            let (x, z) = (ox + dx, oz + dz);
            let Some(c) = ctx.height.land_column(x, z) else {
                continue;
            };
            for y in oy.max(3)..=oy.saturating_add(SIZE - 1).min(c.bed - 4) {
                if chunk.get(x, y, z) != Some(p.air) {
                    continue;
                }
                let roll = below(hash3(ctx.seed, 0x350b, x, y, z), 1000);
                let depth = c.bed - y;
                let flower = if y <= map.sea / 2 {
                    match roll {
                        0 => Flora::HiveDeep,
                        1..30 => Flora::SporeBulb,
                        30..70 => Flora::GlowFern,
                        70..120 => Flora::ShroomPale,
                        _ => continue,
                    }
                } else if c.biome == Biome::SnowRidge && depth < 140 && roll < 82 {
                    Flora::IceBloom
                } else if roll < u64::from(c.rain) / 2 || (c.level > c.bed && roll < 115) {
                    Flora::GlowFern
                } else if roll < 72 {
                    Flora::ShroomPale
                } else {
                    continue;
                };
                let solid = chunk
                    .get(x, y - 1, z)
                    .map_or_else(|| !cave.is_cave(ctx.seed, x, y - 1, z), |b| p.is_rock(b));
                if solid && cave.is_cave(ctx.seed, x, y, z) {
                    chunk.set(x, y, z, p.decor.flora(flower));
                }
            }
        }
    }
}
