//! 树木。起点只由种子和列坐标决定，邻近区块各自写入落在自己范围内的部分。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::land::Species;
use crate::terrain::SEA_LEVEL;
pub use crate::tree_growth::planted_cells_varied;
pub use crate::tree_shapes::Shape;
use crate::tree_shapes::{species, REACH};
use mw_world::{BlockId, Coord};

/// 各生态 `tree_permille` 的上限：掷点超过它的列不用再查气候。
const MAX_PERMILLE: u64 = 130;

// 与候选和逐树相交检查共用边界，不能从默认高度源推测地表。
const MIN_BASE: Coord = SEA_LEVEL + 2;
const MAX_BASE: Coord = 149;
const BELOW_BASE: Coord = 6;
const ABOVE_TRUNK: Coord = 3;
const MAX_TRUNK: Coord = {
    let mut tallest = 0;
    let mut i = 0;
    while i < Shape::ALL.len() {
        let (min, count) = Shape::ALL[i].trunk();
        let height = min + count as Coord - 1;
        if height > tallest {
            tallest = height;
        }
        i += 1;
    }
    tallest
};

/// 一棵树。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    pub x: i64,
    pub z: i64,
    pub base_y: i64,
    pub trunk: i64,
    pub shape: Shape,
    pub species: Species,
}

/// 树木阶段。
#[derive(Clone, Debug, Default)]
pub struct TreeStage;

fn candidate(ctx: &GenCtx, x: i64, z: i64) -> Option<Tree> {
    let h = hash2(ctx.seed, 0x501, x, z);
    let roll = below(h, 1000);
    if roll >= MAX_PERMILLE {
        return None;
    }
    let biome = ctx.climate.biome(ctx.seed, x, z);
    let land = ctx.height.land_column(x, z);
    if roll >= biome.tree_permille() * land.map_or(100, |c| u64::from(c.vegetation)) / 100 {
        return None;
    }
    let shape = Shape::of(biome, h);
    let wide = shape.width();
    let y = ctx.height.surface(ctx.seed, x, z);
    let near: &[(i64, i64)] = if wide > 1 {
        &[(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1)]
    } else {
        &[(1, 0), (-1, 0), (0, 1), (0, -1)]
    };
    let gentle = near
        .iter()
        .all(|(dx, dz)| (ctx.height.surface(ctx.seed, x + dx, z + dz) - y).abs() <= 2);
    let (min, count) = shape.trunk();
    ((land.is_some() || (MIN_BASE..=MAX_BASE).contains(&y)) && gentle).then(|| Tree {
        x,
        z,
        base_y: y,
        trunk: min + below(h.rotate_left(24), count) as i64,
        shape,
        species: species(biome, h),
    })
}

/// 远景里一小块地上的树：只记廓形，不记准确位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canopy {
    /// 树顶高出地面多少格。
    pub rise: i64,
    /// 树冠从上到下多少格。
    pub thick: i64,
    /// 上尖下宽的针叶树，否则是圆冠。
    pub pointed: bool,
    /// 树叶方块。
    pub leaves: BlockId,
}

/// 远景树形。新版山海用真实树位，旧档维持按地貌掷点的近似。
pub fn canopy_in(ctx: &GenCtx, biome: Biome, x0: i64, z0: i64, size: i64) -> Option<Canopy> {
    if let Some(forest) = crate::woodland::active(ctx) {
        return forest.first(ctx, x0, z0, size).map(|s| s.canopy);
    }
    let density = ctx
        .height
        .land_column(x0 + size / 2, z0 + size / 2)
        .map_or(100, |c| u64::from(c.vegetation));
    let permille = biome.tree_permille() * density / 100;
    if permille == 0 {
        return None;
    }
    let h = (z0..z0 + size)
        .flat_map(|z| (x0..x0 + size).map(move |x| hash2(ctx.seed, 0x501, x, z)))
        .find(|&h| below(h, 1000) < permille.min(MAX_PERMILLE))?;
    let shape = Shape::of(biome, h);
    let (min, count) = shape.trunk();
    let trunk = min + below(h.rotate_left(24), count) as i64;
    let p = ctx.palette;
    let (_, leaves) = p.land.wood(species(biome, h), (p.log, p.leaves));
    let (low, high) = shape
        .crown()
        .iter()
        .fold((0, 0), |(low, high), &(dy, _)| (dy.min(low), dy.max(high)));
    Some(Canopy {
        rise: trunk + high,
        thick: high - low + 1,
        pointed: matches!(shape, Shape::Cone | Shape::Giant),
        leaves,
    })
}

/// 该列是否有树。相邻两列不同时长树：后者让位。
pub fn tree_at(ctx: &GenCtx, x: i64, z: i64) -> Option<Tree> {
    if let Some(forest) = crate::woodland::active(ctx) {
        return forest.first(ctx, x, z, 1).map(|s| s.tree);
    }
    let t = candidate(ctx, x, z)?;
    let blocked = [(-1, 0), (0, -1), (-1, -1), (1, -1)]
        .iter()
        .any(|(dx, dz)| candidate(ctx, x + dx, z + dz).is_some());
    (!blocked).then_some(t)
}

impl Stage for TreeStage {
    fn name(&self) -> &'static str {
        "trees"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        if let Some(forest) = crate::woodland::active(ctx) {
            return forest.plant(ctx, chunk);
        }
        let (ox, oy, oz) = chunk.origin();
        if let Some(map) = ctx.height.mountains() {
            if oy <= map.sea + 2 - BELOW_BASE - SIZE
                || oy > map.tree_line() + MAX_TRUNK + ABOVE_TRUNK
            {
                return;
            }
            let possible = [0, -SIZE, SIZE].iter().any(|dx| {
                [0, -SIZE, SIZE].iter().any(|dz| {
                    ctx.height
                        .surface_bounds(ctx.seed, ox + dx, oz + dz)
                        .is_none_or(|(lo, hi)| {
                            oy > lo - BELOW_BASE - SIZE && oy <= hi + MAX_TRUNK + ABOVE_TRUNK
                        })
                })
            });
            if !possible {
                return;
            }
        } else if oy <= MIN_BASE - BELOW_BASE - SIZE || oy > MAX_BASE + MAX_TRUNK + ABOVE_TRUNK {
            return;
        }
        let mut grown = Vec::new();
        for z in oz - REACH..oz + SIZE + REACH {
            for x in ox - REACH..ox + SIZE + REACH {
                let Some(t) = tree_at(ctx, x, z) else {
                    continue;
                };
                if t.base_y + t.trunk + ABOVE_TRUNK < oy || t.base_y - BELOW_BASE >= oy + SIZE {
                    continue;
                }
                grow(ctx, chunk, &t);
                grown.push(t);
            }
        }
        // 藤在所有树长完后再挂，只占空气，不挡别的树冠。
        for t in grown.iter().filter(|t| t.shape == Shape::Jungle) {
            hang_vines(ctx, chunk, t);
        }
    }
}

/// 玩家种下的树苗长成后占的格子：`(树干, 树叶)`。`(x, y, z)` 是树苗所在格。
pub fn planted_cells(
    seed: i64,
    x: Coord,
    y: Coord,
    z: Coord,
    species: Species,
) -> (Vec<[Coord; 3]>, Vec<[Coord; 3]>) {
    let shape = match species {
        Species::Pine | Species::Redwood => Shape::Cone,
        _ => Shape::Round,
    };
    let (min, count) = shape.trunk();
    let h = hash2(seed, 0x503, x, z);
    let trunk = (min + below(h, count) as i64) as Coord;
    let top = y - 1 + trunk;
    let logs = (y..=top).map(|ly| [x, ly, z]).collect();
    let mut leaves = Vec::new();
    for &(dy, r) in shape.crown() {
        for dz in -r..=r {
            for dx in -r..=r {
                if covers(1, r, dx, dz) {
                    leaves.push([x + dx as Coord, top + dy as Coord, z + dz as Coord]);
                }
            }
        }
    }
    (logs, leaves)
}

pub(crate) fn grow(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, t: &Tree) {
    let p = ctx.palette;
    let (log, leaves) = p.land.wood(t.species, (p.log, p.leaves));
    let top = t.base_y + t.trunk;
    let w = t.shape.width();
    for &(dy, r) in t.shape.crown() {
        for dz in -r..r + w {
            for dx in -r..r + w {
                let round = covers(w, r, dx, dz);
                let (bx, by, bz) = (t.x + dx, top + dy, t.z + dz);
                if round && chunk.get(bx, by, bz) == Some(p.air) {
                    chunk.set(bx, by, bz, leaves);
                }
            }
        }
    }
    // 树脂树离地第二格是渗脂的木头，拿刮刀能采。
    let resin = t.species == Species::Resin;
    for dz in 0..w {
        for dx in 0..w {
            // 两格见方的树干往下多长两格，坡地上不悬空。
            let from = t.base_y + 1 - if w > 1 { 2 } else { 0 };
            for y in from..=top {
                let (bx, bz) = (t.x + dx, t.z + dz);
                if chunk
                    .get(bx, y, bz)
                    .is_some_and(|b| b == p.air || b == leaves)
                {
                    let here = if resin && (dx, dz) == (0, 0) && y == t.base_y + 2 {
                        p.land.log_resin
                    } else {
                        log
                    };
                    chunk.set(bx, y, bz, here);
                }
            }
        }
    }
}

/// 雨林大树：最低一层树叶下面按列垂藤，长 2 到 6 格。位置只由树冠形状和列坐标决定。
fn hang_vines(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, t: &Tree) {
    let p = ctx.palette;
    let vine = p.decor.flora(Flora::Vine);
    let Some(&(low, r)) = t.shape.crown().iter().min_by_key(|(dy, _)| *dy) else {
        return;
    };
    let w = t.shape.width();
    for dz in -r..r + w {
        for dx in -r..r + w {
            let trunk = (0..w).contains(&dx) && (0..w).contains(&dz);
            let (x, z) = (t.x + dx, t.z + dz);
            let h = hash2(ctx.seed, 0x502, x, z);
            if trunk || !covers(w, r, dx, dz) || below(h, 100) >= 22 {
                continue;
            }
            let top = t.base_y + t.trunk + low;
            let len = 2 + below(h.rotate_left(24), 5) as i64;
            for y in (top - len..top).rev() {
                match chunk.get(x, y, z) {
                    Some(b) if b == p.air => {
                        chunk.set(x, y, z, vine);
                    }
                    Some(b) if b != vine => break,
                    _ => {}
                }
            }
        }
    }
}

/// 离树干（一格或两格见方）的距离削成圆冠后，(dx, dz) 是否在这层里。
pub(crate) fn covers(w: i64, r: i64, dx: i64, dz: i64) -> bool {
    let ex = (-dx).max(dx - (w - 1)).max(0);
    let ez = (-dz).max(dz - (w - 1)).max(0);
    r < 2 || ex * ex + ez * ez <= r * r + r / 2
}
