//! 矿量补充：在原有矿床之外撒小矿团，再铺一层不带矿根的大矿脉。
//!
//! 原有矿床格距 96 格，下矿很难见到矿。这里单挂一个阶段，原有矿脉的位置和内容不变；
//! 两部分都只替换岩石。新矿脉没有矿根和露头，钻机能开采的位置不增加。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2, hash3};
use crate::ores::{Deposit, DepositKind, ScatteredDeposits, MAX_RADIUS};
use crate::palette::Palette;
use crate::WorldGen;

/// 阶段名。
pub const STAGE: &str = "abundant-ores";

/// 小矿团：`(矿石序号, 最低, 最高, 每个 16³ 单元出现的千分点)`。序号见 [`crate::palette::ORE_NAMES`]。
pub(crate) const CLUSTERS: [(usize, i64, i64, u64); 8] = [
    (2, 24, 79, 420), // 煤
    (0, 8, 71, 360),  // 铁
    (1, 24, 79, 300), // 铜
    (3, 16, 55, 210), // 锡
    (4, 16, 63, 90),  // 锌
    (5, 5, 47, 90),   // 镍
    (7, 5, 47, 90),   // 石英
    (6, 5, 31, 90),   // 硫
];
pub(crate) const CLUSTER_RADIUS: i64 = 2;

/// 大矿脉的格距、离格边的最小距离和出现率。
pub(crate) const CELL: i64 = 64;
const MARGIN: i64 = 8;
pub(crate) const PRESENCE_PERCENT: u64 = 80;

/// 离地表至少这么多格，地表层保持完整。
pub(crate) const COVER: i64 = 4;

/// 见模块说明。
pub struct AbundantOreStage {
    veins: Vec<DepositKind>,
    weights: Vec<u32>,
}

impl AbundantOreStage {
    /// 大矿脉沿用本土默认矿床表的高度、半径和成分。
    pub fn new(palette: &Palette) -> Self {
        let mut veins = ScatteredDeposits::native_default(palette).kinds;
        let weights = veins.iter().map(|k| k.weight).collect();
        for k in &mut veins {
            k.root = k.main.0;
        }
        Self { veins, weights }
    }

    /// 格点 (`gx`, `gz`) 上的大矿脉。
    fn vein(&self, ctx: &GenCtx, seed: i64, gx: i64, gz: i64) -> Option<Deposit> {
        if below(hash2(seed, 0x311, gx, gz), 100) >= PRESENCE_PERCENT {
            return None;
        }
        let span = (CELL - 2 * MARGIN) as u64;
        let x = gx * CELL + MARGIN + below(hash2(seed, 0x312, gx, gz), span) as i64;
        let z = gz * CELL + MARGIN + below(hash2(seed, 0x313, gx, gz), span) as i64;
        let total: u32 = self.weights.iter().sum();
        let mut roll = below(hash2(seed, 0x314, gx, gz), u64::from(total));
        let kind = self.weights.iter().position(|&w| {
            let hit = roll < u64::from(w);
            roll = roll.saturating_sub(u64::from(w));
            hit
        })?;
        let k = &self.veins[kind];
        let top = (ctx.height.surface(ctx.seed, x, z) - COVER).min(k.y_max);
        if top < k.y_min {
            return None;
        }
        let y = k.y_min + below(hash2(seed, 0x315, gx, gz), (top - k.y_min + 1) as u64) as i64;
        Some(Deposit { x, y, z, kind })
    }

    fn apply_veins(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let seed = hash2(ctx.seed, 0x310, 0, 0) as i64;
        let cells =
            |o: i64| (o - MAX_RADIUS).div_euclid(CELL)..=(o + SIZE + MAX_RADIUS).div_euclid(CELL);
        for gz in cells(oz) {
            for gx in cells(ox) {
                let Some(d) = self.vein(ctx, seed, gx, gz) else {
                    continue;
                };
                let r = self.veins[d.kind].radius;
                for y in oy.max(d.y - r)..(oy + SIZE).min(d.y + r + 1) {
                    for z in oz.max(d.z - r)..(oz + SIZE).min(d.z + r + 1) {
                        for x in ox.max(d.x - r)..(ox + SIZE).min(d.x + r + 1) {
                            if !is_rock(ctx, chunk, x, y, z) {
                                continue;
                            }
                            if let Some(b) = d.block_at(seed, &self.veins, x, y, z) {
                                chunk.set(x, y, z, b);
                            }
                        }
                    }
                }
            }
        }
    }

    /// 每个单元每种矿至多一团，位置只由种子和单元编号决定；边缘随机缺角。
    fn apply_clusters(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let base = [ox, oy, oz].map(|o| o.div_euclid(SIZE));
        let r = CLUSTER_RADIUS;
        for (i, &(ore, y_min, y_max, permille)) in CLUSTERS.iter().enumerate() {
            if y_max + r < oy || y_min - r >= oy + SIZE {
                continue;
            }
            for n in 0..27 {
                let c = [n % 3, n / 3 % 3, n / 9].map(|d| d - 1);
                let c = [base[0] + c[0], base[1] + c[1], base[2] + c[2]];
                let h = hash3(ctx.seed, 0xC00 + i as u32, c[0], c[1], c[2]);
                if below(h, 1000) >= permille {
                    continue;
                }
                let at = |a: usize| {
                    c[a] * SIZE + below(h.rotate_left(16 + a as u32 * 16), SIZE as u64) as i64
                };
                let a = [at(0), at(1), at(2)];
                if !(y_min..=y_max).contains(&a[1]) {
                    continue;
                }
                for z in (a[2] - r).max(oz)..=(a[2] + r).min(oz + SIZE - 1) {
                    for y in (a[1] - r).max(oy)..=(a[1] + r).min(oy + SIZE - 1) {
                        for x in (a[0] - r).max(ox)..=(a[0] + r).min(ox + SIZE - 1) {
                            let d2 = (x - a[0]).pow(2) + (y - a[1]).pow(2) + (z - a[2]).pow(2);
                            if d2 > r * r
                                || (d2 > (r - 1).pow(2)
                                    && below(hash3(ctx.seed, 0xC80, x, y, z), 100) < 40)
                                || !is_rock(ctx, chunk, x, y, z)
                                || y > ctx.height.surface(ctx.seed, x, z) - COVER
                            {
                                continue;
                            }
                            chunk.set(x, y, z, ctx.palette.ore[ore]);
                        }
                    }
                }
            }
        }
    }
}

fn is_rock(ctx: &GenCtx, chunk: &dyn ChunkAccess, x: i64, y: i64, z: i64) -> bool {
    chunk.get(x, y, z).is_some_and(|b| ctx.palette.is_rock(b))
}

impl Stage for AbundantOreStage {
    fn name(&self) -> &'static str {
        STAGE
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        self.apply_veins(ctx, chunk);
        self.apply_clusters(ctx, chunk);
    }
}

/// 挂到主世界：排在深层晶矿之后，不挤占它；没有那一阶段时排在稀有矿之后。
pub fn mount(world: &mut WorldGen) {
    let stage = Box::new(AbundantOreStage::new(&world.palette));
    let after = if world.stage_names().contains(&"mainline-ores") {
        "mainline-ores"
    } else {
        "rare-ores"
    };
    world.insert_after(after, stage);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{ChunkPos, LocalPos, Registry};

    /// 一片区域里各普通矿石和矿根的格数。
    fn count(world: &WorldGen) -> (usize, usize) {
        let (mut ore, mut root) = (0, 0);
        for (cx, cz) in (-6..6).flat_map(|x| (-6..6).map(move |z| (x, z))) {
            for cy in 0..5 {
                let chunk = world.chunk(ChunkPos::new(cx, cy, cz));
                for i in 0..4096u16 {
                    let b = chunk.get(LocalPos {
                        x: (i % 16) as u8,
                        y: (i / 256) as u8,
                        z: (i / 16 % 16) as u8,
                    });
                    ore += usize::from(world.palette.ore.contains(&b));
                    root += usize::from(world.palette.root.contains(&b));
                }
            }
        }
        (ore, root)
    }

    #[test]
    fn adds_much_more_ore_without_new_roots() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let plain = WorldGen::standard(2026, palette.clone());
        let mut rich = WorldGen::standard(2026, palette);
        mount(&mut rich);
        let ((before, roots), (after, roots_after)) = (count(&plain), count(&rich));
        let per_column = after / 144;
        assert!((90..220).contains(&per_column), "{per_column}");
        assert!(after > before * 3, "{before} {after}");
        assert_eq!(roots, roots_after);
    }
}
