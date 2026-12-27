//! 天然喷气孔：蒸林地表成对冒出，挖不走，地热井只能挨着它建。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::generator::GenCtx;
use crate::hash::{below, hash2};
use crate::terrain::SEA_LEVEL;

const CELL: i64 = 48;
const PRESENT_PERCENT: u64 = 40;
const SALT: u32 = 0xb00;

/// 48 × 48 格内的一处喷气孔（两格，沿 x 相邻）的西侧那格。
pub fn vent_at(ctx: &GenCtx, gx: i64, gz: i64) -> Option<(i64, i64)> {
    if below(hash2(ctx.seed, SALT, gx, gz), 100) >= PRESENT_PERCENT {
        return None;
    }
    let h = hash2(ctx.seed, SALT + 1, gx, gz);
    let (x, z) = (
        gx * CELL + below(h, (CELL - 1) as u64) as i64,
        gz * CELL + below(h >> 32, CELL as u64) as i64,
    );
    let ok = ctx.climate.biome(ctx.seed, x, z) == Biome::SteamForest
        && ctx.height.surface(ctx.seed, x, z) > SEA_LEVEL;
    ok.then_some((x, z))
}

/// 把落在本区块里的喷气孔嵌进地表。两格同高，跨区块时各放各的。
pub(crate) fn place(ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, _, oz) = chunk.origin();
    let (x1, z1) = (ox + SIZE - 1, oz + SIZE - 1);
    for gz in oz.div_euclid(CELL)..=z1.div_euclid(CELL) {
        for gx in (ox - 1).div_euclid(CELL)..=x1.div_euclid(CELL) {
            let Some((x, z)) = vent_at(ctx, gx, gz) else {
                continue;
            };
            let y = ctx.height.surface(ctx.seed, x, z);
            for x in [x, x + 1] {
                if (ox..=x1).contains(&x) && (oz..=z1).contains(&z) && chunk.get(x, y, z).is_some()
                {
                    chunk.set(x, y, z, ctx.palette.vent);
                }
            }
        }
    }
}
