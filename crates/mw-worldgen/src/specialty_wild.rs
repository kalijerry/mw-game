//! 其余地貌带的特产：每带一样，只按种子自然散布，不参与出生点保底。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::generator::GenCtx;
use crate::hash::{below, hash2};
use crate::terrain::SEA_LEVEL;

/// `(地貌带, 名称)`；方块名是 `base:specialty_<名称>`，下标即 `Palette::wild` 里的位置。
pub const WILD: [(Biome, &str); 15] = [
    (Biome::Taiga, "resin_knot"),
    (Biome::Scrub, "saltbush"),
    (Biome::Meadow, "blue_flax"),
    (Biome::Highland, "heather"),
    (Biome::Riverbank, "water_willow"),
    (Biome::Wetland, "peat_clod"),
    (Biome::SnowRidge, "snow_salt"),
    (Biome::GravelFlat, "magnet_weed"),
    (Biome::LavenderHills, "oil_spike"),
    (Biome::FlowerPlain, "nectar_cup"),
    (Biome::Redwood, "tannin_bark"),
    (Biome::Rainforest, "latex_gourd"),
    (Biome::Grove, "wax_berry"),
    (Biome::BirchForest, "birch_curl"),
    (Biome::GoldenWood, "gilt_fungus"),
];

const CELL: i64 = 32;
const PRESENT_PERCENT: u64 = 40;

/// 32 × 32 格内的采集点，规则同三种保底特产。
pub fn wild_at(ctx: &GenCtx, s: usize, gx: i64, gz: i64) -> Option<(i64, i64)> {
    let salt = 0x900 + s as u32 * 0x20;
    if below(hash2(ctx.seed, salt, gx, gz), 100) >= PRESENT_PERCENT {
        return None;
    }
    let h = hash2(ctx.seed, salt + 0x10, gx, gz);
    let (x, z) = (
        gx * CELL + below(h, CELL as u64) as i64,
        gz * CELL + below(h >> 32, CELL as u64) as i64,
    );
    let ok = ctx.climate.biome(ctx.seed, x, z) == WILD[s].0
        && ctx.height.surface(ctx.seed, x, z) > SEA_LEVEL;
    ok.then_some((x, z))
}

/// 把落在本区块里的采集点放到地表上。
pub(crate) fn place(ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, _, oz) = chunk.origin();
    let (x1, z1) = (ox + SIZE - 1, oz + SIZE - 1);
    for s in 0..WILD.len() {
        for gz in oz.div_euclid(CELL)..=z1.div_euclid(CELL) {
            for gx in ox.div_euclid(CELL)..=x1.div_euclid(CELL) {
                let Some((x, z)) = wild_at(ctx, s, gx, gz) else {
                    continue;
                };
                if !(ox..=x1).contains(&x) || !(oz..=z1).contains(&z) {
                    continue;
                }
                let y = ctx.height.surface(ctx.seed, x, z) + 1;
                if chunk.get(x, y, z) == Some(ctx.palette.air) {
                    chunk.set(x, y, z, ctx.palette.wild[s]);
                }
            }
        }
    }
}
