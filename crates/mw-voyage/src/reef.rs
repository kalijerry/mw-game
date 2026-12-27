//! 浮礁带：虚空里的浮礁世界、落脚点，以及用汲能器从能量簇取电。
//!
//! 浮礁的布局与能量簇的储能规则在 `mw_ruins`，这里只把它们接成一个远行目的地。

use mw_ruins::world_frontier_islands::{cluster_id, Cluster};
use mw_ruins::{
    island_in_cell, island_worldgen, IslandBlocks, IslandConfig, IslandPlan, IslandStage,
    SeededRolls, Theme,
};
use mw_worldgen::{Palette, WorldGen};

/// 浮礁带在生成器目录里的预设名。
pub const PRESET: &str = "reef";
/// 浮礁带的维度标识。
pub const DIMENSION: &str = "base:reef";
/// 汲能器物品键。
pub const TAP: &str = "handheld_tap";
/// 汲能器取一次电：空电池换满电池。
pub const EMPTY_CELL: &str = "cell_t1_empty";
/// 充好的电池。
pub const FULL_CELL: &str = "cell_t1";

/// 能量簇容量与每秒恢复量，与分片数据一致。
const CAPACITY: u64 = 1000;
const RECOVER: u64 = 2;
/// 落脚处找岛时向外扩几圈岛格。
const SEARCH: i64 = 8;

/// 岛的高度压在落脚点搜索范围之内。
fn config() -> IslandConfig {
    IslandConfig {
        y_min: 64,
        y_max: 96,
        ..IslandConfig::default()
    }
}

/// 按种子造浮礁带生成器。
pub fn reef_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    let block = |name: &str| {
        let found = palette.outer.block(name);
        found.ok_or_else(|| format!("方块表里没有 {name}"))
    };
    let three = |names: [&str; 3]| -> Result<_, String> {
        Ok([block(names[0])?, block(names[1])?, block(names[2])?])
    };
    let rock = three(["reef_crystal_rock", "reef_slag_rock", "reef_tundra_soil"])?;
    let blocks = IslandBlocks {
        rock,
        soil: rock,
        core: rock,
        cluster: three([
            "energy_cluster_crystal",
            "energy_cluster_slag",
            "energy_cluster_tundra",
        ])?,
        specialty: three([
            "specialty_reef_crystal",
            "specialty_reef_slag",
            "specialty_reef_tundra",
        ])?,
        // 冻土礁没有自己的矿，矿格就是冻土。
        ore: three(["ore_reef_crystal", "ore_reef_slag", "reef_tundra_soil"])?,
        outcrop: [None; 3],
    };
    let stage = IslandStage {
        cfg: config(),
        blocks,
    };
    Ok(island_worldgen(seed, palette, stage))
}

/// 离 `(x, z)` 最近的浮礁。
fn nearest(seed: i64, x: i64, z: i64) -> Option<IslandPlan> {
    let cfg = config();
    let rolls = SeededRolls { seed };
    let (cx, cz) = (x.div_euclid(cfg.cell), z.div_euclid(cfg.cell));
    (-SEARCH..=SEARCH)
        .flat_map(|dx| (-SEARCH..=SEARCH).map(move |dz| (cx + dx, cz + dz)))
        .filter_map(|(a, b)| island_in_cell(&cfg, &rolls, a, b))
        .min_by_key(|p| {
            let [px, _, pz] = p.center;
            (px.abs_diff(x).max(pz.abs_diff(z)), px, pz)
        })
}

/// 浮礁带的落脚点：`(x, z)` 附近那座浮礁上避开能量簇和特产的一格，它右边两格也在岛上。
pub fn landing_column(seed: i64, x: i64, z: i64) -> Option<(i64, i64)> {
    let [cx, _, cz] = nearest(seed, x, z)?.center;
    Some((cx + 3, cz + 3))
}

/// 这个方块是不是能量簇。
pub fn is_cluster(name: &str) -> bool {
    [Theme::Crystal, Theme::Slag, Theme::Tundra]
        .into_iter()
        .any(|t| cluster_id(t) == name)
}

/// 一座簇的储能记录。
#[derive(Clone, Copy, Debug)]
pub struct Charge {
    cluster: Cluster,
    at_ms: u64,
}

impl Charge {
    /// 第一次碰到的簇是满的。
    pub fn full(now_ms: u64) -> Self {
        Self {
            cluster: Cluster::full(CAPACITY, RECOVER),
            at_ms: now_ms,
        }
    }

    /// 取一节电池的电。储能不够时返回还要等的秒数。
    pub fn draw(&mut self, now_ms: u64) -> Result<(), u64> {
        let secs = now_ms.saturating_sub(self.at_ms) / 1000;
        self.at_ms += secs * 1000;
        // 回满之后再过多久都一样，封顶免得空转。
        self.cluster.advance(0, secs.min(CAPACITY / RECOVER));
        let gap = CAPACITY - self.cluster.stored;
        if gap > 0 {
            return Err(gap.div_ceil(RECOVER));
        }
        self.cluster.stored = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::coord;
    use mw_world::{ChunkPos, Registry};

    /// 落脚点和它右边两格都是实地，头顶是空的。
    #[test]
    fn lands_on_solid_ground() {
        for seed in [1, 7, 2026] {
            let p = Palette::register(&mut Registry::new()).unwrap();
            let gen = reef_world(seed, p.clone()).unwrap();
            let (x, z) = landing_column(seed, 0, 0).expect("附近有浮礁");
            let top = nearest(seed, 0, 0).unwrap().center[1];
            for x in [x, x + 2] {
                let at = |y: i64| {
                    let pos = ChunkPos::new(
                        coord(x.div_euclid(16) as i32),
                        coord(y.div_euclid(16) as i32),
                        coord(z.div_euclid(16) as i32),
                    );
                    let chunk = gen.chunk(pos);
                    let local = [x, y, z].map(|v| v.rem_euclid(16) as usize);
                    let found = chunk
                        .iter()
                        .find(|(at, _)| [at.x, at.y, at.z].map(usize::from) == local);
                    found.map(|(_, b)| b)
                };
                assert_ne!(at(top), Some(mw_world::AIR), "seed {seed}");
                assert_eq!(at(top + 1), Some(mw_world::AIR), "seed {seed}");
            }
        }
    }

    /// 取一次就见底，恢复满了才能再取。
    #[test]
    fn cluster_recovers_before_the_next_draw() {
        let mut charge = Charge::full(0);
        assert_eq!(charge.draw(0), Ok(()));
        assert_eq!(charge.draw(0), Err(500));
        assert_eq!(charge.draw(100_500), Err(400));
        assert_eq!(charge.draw(500_000), Ok(()));
    }
}
