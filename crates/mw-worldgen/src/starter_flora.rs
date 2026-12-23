//! 开局植物：出生点旁补一丛浆果、一片纤维草和一棵树脂树，保证胶、绳和早期食物有来源。
//!
//! 和开局矿一样记在保底记录里（序号从 [`FLORA_BASE`] 起），存档和服务端照样恢复。

use crate::access::{ChunkAccess, SIZE};
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage};
use crate::land::Species;
use crate::specialty::Override;
use crate::terrain::SEA_LEVEL;
use crate::tree_shapes::{Shape, REACH};
use crate::trees::{grow, tree_at, Tree};
use crate::WorldGen;

/// 开局植物在保底记录里的序号起点。
pub(crate) const FLORA_BASE: usize = 2000;
const BERRY: usize = FLORA_BASE;
const FIBER: usize = FLORA_BASE + 1;
const RESIN: usize = FLORA_BASE + 2;

/// 每样植物离出生点的水平距离，格。
const WANT: [(usize, i64); 3] = [(BERRY, 18), (FIBER, 22), (RESIN, 30)];
/// 一丛里各株相对记录点的偏移。
const PATCH: [(i64, i64); 4] = [(0, 0), (2, 1), (-1, 2), (1, -2)];
const RESIN_TRUNK: i64 = 5;

/// 落点连同周围两格都是干地、坡缓、没有天然的树。
fn open(wg: &WorldGen, c: (i64, i64)) -> bool {
    let y = wg.height.surface(wg.seed, c.0, c.1);
    let ctx = wg.ctx();
    y > SEA_LEVEL + 1
        && y < 150
        && (-2..=2).all(|dx| {
            (-2..=2).all(|dz| {
                let near = wg.height.surface(wg.seed, c.0 + dx, c.1 + dz);
                near > SEA_LEVEL
                    && (near - y).abs() <= 2
                    && tree_at(&ctx, c.0 + dx, c.1 + dz).is_none()
            })
        })
}

/// 为 `at` 处的出生点选三处落点。朝一个方向找不到空地就换方向、加远。
pub(crate) fn plan(wg: &WorldGen, at: (i64, i64)) -> Vec<Override> {
    const DIRS: [(i64, i64); 8] = [
        (10, 0),
        (7, 7),
        (0, 10),
        (-7, 7),
        (-10, 0),
        (-7, -7),
        (0, -10),
        (7, -7),
    ];
    let mut taken: Vec<(i64, i64)> = Vec::new();
    WANT.iter()
        .enumerate()
        .map(|(n, &(specialty, distance))| {
            let first = (wg.seed.unsigned_abs() % 8) as usize + n * 3;
            let spot = |i: usize| {
                let (dx, dz) = DIRS[(first + i) % 8];
                let d = distance + (i / 8) as i64 * 8;
                (at.0 + dx * d / 10, at.1 + dz * d / 10)
            };
            let free = |c: &(i64, i64)| {
                taken
                    .iter()
                    .all(|t| (t.0 - c.0).abs().max((t.1 - c.1).abs()) > 6)
            };
            let (x, z) = (0..32)
                .map(spot)
                .find(|c| free(c) && open(wg, *c))
                .unwrap_or_else(|| spot(0));
            taken.push((x, z));
            Override { specialty, x, z }
        })
        .collect()
}

struct FloraStage {
    sites: Vec<Override>,
}

impl Stage for FloraStage {
    fn name(&self) -> &'static str {
        "starter_flora"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, _, oz) = chunk.origin();
        let reach = REACH + 1;
        for o in self.sites.iter().filter(|o| {
            o.x + reach >= ox
                && o.x - reach < ox + SIZE
                && o.z + reach >= oz
                && o.z - reach < oz + SIZE
        }) {
            match o.specialty {
                RESIN => resin_tree(ctx, chunk, (o.x, o.z)),
                BERRY => patch(ctx, chunk, (o.x, o.z), Flora::BerryBush),
                _ => patch(ctx, chunk, (o.x, o.z), Flora::FiberGrass),
            }
        }
    }
}

fn patch(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, at: (i64, i64), flora: Flora) {
    let p = ctx.palette;
    for (dx, dz) in PATCH {
        let (x, z) = (at.0 + dx, at.1 + dz);
        let y = ctx.height.surface(ctx.seed, x, z);
        if y <= SEA_LEVEL || chunk.get(x, y, z) == Some(p.air) {
            continue;
        }
        if chunk
            .get(x, y + 1, z)
            .is_some_and(|b| b == p.air || p.decor.is_flora(b))
        {
            chunk.set(x, y + 1, z, p.decor.flora(flora));
        }
    }
}

fn resin_tree(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, at: (i64, i64)) {
    let p = ctx.palette;
    let base_y = ctx.height.surface(ctx.seed, at.0, at.1);
    // 树干位置上的草先清掉，不然树干会缺一截。
    for y in base_y + 1..=base_y + RESIN_TRUNK {
        if chunk
            .get(at.0, y, at.1)
            .is_some_and(|b| p.decor.is_flora(b))
        {
            chunk.set(at.0, y, at.1, p.air);
        }
    }
    grow(
        ctx,
        chunk,
        &Tree {
            x: at.0,
            z: at.1,
            base_y,
            trunk: RESIN_TRUNK,
            shape: Shape::Round,
            species: Species::Resin,
        },
    );
}

/// 把记录里的开局植物装进生成器；没有这类记录时什么都不做。
pub(crate) fn install(wg: &mut WorldGen, overrides: &[Override]) {
    let sites: Vec<Override> = overrides
        .iter()
        .filter(|o| (BERRY..=RESIN).contains(&o.specialty))
        .cloned()
        .collect();
    if !sites.is_empty() {
        wg.insert_after("decor", Box::new(FloraStage { sites }));
    }
}

#[cfg(test)]
mod tests;
