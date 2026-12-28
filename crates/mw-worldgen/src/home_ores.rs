//! 本土区域表里另外四种矿脉：铝土、银、铬、铀。
//!
//! `standard` 预设的 `ores` 阶段只有五种本土矿。这里单挂一个阶段，原有矿脉的位置和内容不变。
//! 权重、深度、半径和伴生比例照 `mw-oredist/data/regions/home.json`。

use crate::generator::{GenCtx, Stage};
use crate::hash::hash2;
use crate::ores::{DepositKind, DepositSource, ScatteredDeposits};
use crate::palette::{BlockId, Palette};
use crate::stages::OreStage;
use crate::terrain::HeightSource;
use crate::{ChunkAccess, WorldGen};

/// 和原有矿脉错开散点的种子盐。
const SALT: i64 = 0x686f_6d65_6f72_6573;

/// 原有五种权重合计 110、出现率 65%；这四种合计 30，按比例取出现率。
const PRESENCE_PERCENT: u64 = 18;

struct HomeOres(ScatteredDeposits);

/// 地表高度仍按世界种子算，只有散点用加盐的种子。
struct Surface<'a>(&'a dyn HeightSource, i64);

impl HeightSource for Surface<'_> {
    fn surface(&self, _: i64, x: i64, z: i64) -> i64 {
        self.0.surface(self.1, x, z)
    }
}

impl Stage for HomeOres {
    fn name(&self) -> &'static str {
        "home-ores"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let salted = Salted {
            inner: &self.0,
            seed: ctx.seed,
        };
        let ctx = GenCtx {
            seed: ctx.seed,
            palette: ctx.palette,
            height: ctx.height,
            climate: ctx.climate,
            deposits: &salted,
        };
        OreStage.apply(&ctx, chunk);
    }
}

struct Salted<'a> {
    inner: &'a ScatteredDeposits,
    seed: i64,
}

impl DepositSource for Salted<'_> {
    fn kinds(&self) -> &[DepositKind] {
        self.inner.kinds()
    }

    fn anchors_in(
        &self,
        seed: i64,
        height: &dyn HeightSource,
        x0: i64,
        z0: i64,
        x1: i64,
        z1: i64,
    ) -> Vec<crate::ores::Deposit> {
        let salted = hash2(seed, 0x30f, SALT, 0) as i64;
        let height = Surface(height, self.seed);
        self.inner.anchors_in(salted, &height, x0, z0, x1, z1)
    }
}

/// 这个阶段要用到的方块名。宿主把存档里登记过的补进生成器的编号表。
pub const HOME_ORE_BLOCKS: [&str; 5] = [
    "base:ore_bauxite",
    "base:ore_silver",
    "base:ore_chromium",
    "base:ore_uranium",
    "base:ore_fluorite",
];

/// 在 `ores` 之后挂上四种矿脉。`ids` 顺序同 [`HOME_ORE_BLOCKS`]，没登记的矿种跳过；
/// 一种都没有时什么也不挂。
pub fn mount(world: &mut WorldGen, ids: [Option<BlockId>; 5]) {
    let deposits = deposits(&world.palette, ids);
    if !deposits.kinds.is_empty() {
        world.insert_after("ores", Box::new(HomeOres(deposits)));
    }
}

pub(crate) fn deposits(p: &Palette, ids: [Option<BlockId>; 5]) -> ScatteredDeposits {
    let [bauxite, silver, chromium, uranium, fluorite] = ids;
    let [iron, copper, tin, zinc, nickel, quartz] = [0, 1, 3, 4, 5, 7].map(|i| p.ore[i]);
    let kind = |weight, (y_min, y_max), radius, main: BlockId, companions, trace, root: usize| {
        DepositKind {
            weight,
            y_min,
            y_max,
            radius,
            main: (main, 7),
            companions,
            trace: Some((trace, 1)),
            root: p.root[root],
            outcrop: None,
        }
    };
    let mut silver_with = vec![(copper, 2)];
    silver_with.extend(fluorite.map(|f| (f, 2)));
    let kinds: Vec<_> = [
        bauxite.map(|b| kind(12, (44, 80), 6, b, vec![(iron, 2)], quartz, 0)),
        silver.map(|b| kind(8, (20, 50), 8, b, silver_with, zinc, 1)),
        chromium.map(|b| kind(6, (5, 28), 10, b, vec![(iron, 2)], nickel, 4)),
        uranium.map(|b| kind(4, (5, 24), 10, b, vec![(tin, 2)], quartz, 4)),
    ]
    .into_iter()
    .flatten()
    .collect();
    ScatteredDeposits {
        kinds,
        presence_percent: PRESENCE_PERCENT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, BlockRegistry, Registry};

    #[test]
    fn every_kind_has_deposits_and_missing_blocks_mount_nothing() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let ids = HOME_ORE_BLOCKS.map(|n| {
            if reg.lookup(n).is_none() {
                reg.register(BlockDef::solid(n, 1)).unwrap();
            }
            reg.lookup(n)
        });
        let mut world = WorldGen::standard(2026, palette.clone());
        let found = deposits(&world.palette, ids).anchors_in(
            2026,
            &*world.height,
            -1024,
            -1024,
            1024,
            1024,
        );
        for kind in 0..4 {
            assert!(found.iter().any(|d| d.kind == kind), "{kind}");
        }
        mount(&mut world, [None; 5]);
        assert!(!world.stage_names().contains(&"home-ores"));
        mount(&mut world, ids);
        assert_eq!(world.stage_names(), {
            let mut names = WorldGen::standard(2026, palette).stage_names();
            let at = names.iter().position(|n| *n == "ores").unwrap();
            names.insert(at + 1, "home-ores");
            names
        });
    }
}
