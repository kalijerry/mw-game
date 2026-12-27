//! 三个外域的地形：本土的起伏与洞穴，各自的风化层地表、特产植物和区域矿表。

use crate::skin::{block, region_table, Flora, Regolith};
use mw_oredist::{RegionDeposits, ScatterStage};
use mw_worldgen::{Palette, WorldGen};

/// 远外域在生成器目录里的预设名。
pub const FAR_PRESET: &str = "far";
/// 远外域的维度标识。
pub const FAR_DIMENSION: &str = "base:far";
/// 近外域的预设名。
pub const NEAR_PRESET: &str = "near";
/// 近外域的维度标识。
pub const NEAR_DIMENSION: &str = "base:near";
/// 深外域的预设名。
pub const DEEP_PRESET: &str = "deep";
/// 深外域的维度标识。
pub const DEEP_DIMENSION: &str = "base:deep";

/// 一个外域的地表：用哪张矿表、表面和表层下是什么、长什么特产。
pub(crate) struct Land {
    pub(crate) region: &'static str,
    pub(crate) top: &'static str,
    pub(crate) under: &'static str,
    pub(crate) plants: &'static [&'static str],
}

const NEAR: Land = Land {
    region: "near",
    top: "regolith_t1",
    under: "regolith_t1",
    plants: &["specialty_near_spore_bloom", "specialty_near_rime_flower"],
};
const FAR: Land = Land {
    region: "far",
    top: "regolith_t2",
    under: "regolith_t1",
    plants: &["specialty_far_ash_cap", "specialty_far_slag_bloom"],
};
const DEEP: Land = Land {
    region: "deep",
    top: "vacuum_dust",
    under: "regolith_t3",
    plants: &["specialty_deep_glow_lichen"],
};

/// 保留自标准生成器的阶段；树木、花草和本土特产在外域没有。
const KEPT: [&str; 5] = ["terrain", "caves", "lava", "ores", "support"];

/// 按种子造近外域生成器。
pub fn near_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    outer_world(&NEAR, seed, palette)
}

/// 按种子造远外域生成器。
pub fn far_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    outer_world(&FAR, seed, palette)
}

/// 按种子造深外域生成器。
pub fn deep_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    outer_world(&DEEP, seed, palette)
}

fn outer_world(land: &Land, seed: i64, palette: Palette) -> Result<WorldGen, String> {
    let table = region_table(land.region, &palette)?;
    let resolve = |name: &str| block(&palette, name);
    let deposits = RegionDeposits::standard(&table, &resolve).map_err(|e| e.to_string())?;
    let trace = table.scatter.as_ref().map(|s| s.trace.as_str());
    let trace = trace.and_then(|n| block(&palette, n));
    let trace = trace.ok_or("矿表缺少零散矿点的方块")?;
    let scatter = ScatterStage::from_table(&table, trace).map_err(|e| e.to_string())?;
    let skin = Regolith::new(land, &palette)?;
    let flora = Flora::new(land, &palette)?;
    let mut gen = WorldGen::standard(seed, palette);
    gen.deposits = Box::new(deposits);
    gen.stages.retain(|s| KEPT.contains(&s.name()));
    gen.insert_after("ores", Box::new(scatter));
    gen.insert_after("region-scatter", Box::new(flora));
    gen.insert_after("lava", Box::new(skin));
    Ok(gen)
}

/// `(x, z)` 四周 `reach` 格内最近的 `ore` 矿床中心；没有返回 `None`。`gen` 须是本模块造的外域。
pub fn nearest_ore(gen: &WorldGen, ore: &str, x: i64, z: i64, reach: i64) -> Option<(i64, i64)> {
    let ore = block(&gen.palette, ore)?;
    let ctx = gen.ctx();
    let kinds = ctx.deposits.kinds();
    ctx.deposits
        .anchors_in(
            ctx.seed,
            ctx.height,
            x - reach,
            z - reach,
            x + reach,
            z + reach,
        )
        .into_iter()
        .filter(|d| kinds[d.kind].main.0 == ore)
        .map(|d| (d.x, d.z))
        .min_by_key(|&(dx, dz)| ((dx - x).pow(2) + (dz - z).pow(2), dx, dz))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::coord;
    use mw_world::{ChunkPos, Registry};

    fn world(seed: i64) -> (WorldGen, Palette) {
        let p = Palette::register(&mut Registry::new()).unwrap();
        (far_world(seed, p.clone()).unwrap(), p)
    }

    #[test]
    fn keeps_only_the_outer_stages() {
        let (gen, _) = world(7);
        assert_eq!(
            gen.stage_names(),
            [
                "terrain",
                "caves",
                "lava",
                "regolith",
                "ores",
                "region-scatter",
                "outer-flora",
                "support"
            ]
        );
    }

    /// 出生点附近找得到钨矿床，矿床深处是钨矿，地表是风化层、没有草。
    #[test]
    fn has_tungsten_below_and_regolith_on_top() {
        let (gen, p) = world(7);
        let tungsten = p.outer.block("ore_tungsten").unwrap();
        let top = p.outer.block("regolith_t2").unwrap();
        let (x, z) = nearest_ore(&gen, "ore_tungsten", 0, 0, 512).expect("512 格内有钨矿床");
        let (mut ore, mut skin, mut grass, mut wet) = (0, 0, 0, 0);
        for cx in -1..=1 {
            for cz in -1..=1 {
                for y in 0..8 {
                    let pos =
                        ChunkPos::new(coord((x >> 4) as i32 + cx), y, coord((z >> 4) as i32 + cz));
                    for (_, b) in gen.chunk(pos).iter() {
                        ore += usize::from(b == tungsten);
                        skin += usize::from(b == top);
                        grass += usize::from(b == p.grass);
                        wet += usize::from(b == p.water);
                    }
                }
            }
        }
        assert!(ore > 50, "钨矿 {ore}");
        assert!(skin > 500, "风化层 {skin}");
        assert_eq!((grass, wet), (0, 0));
    }

    /// 挂上扩展矿表后，远外域保留 `far_uranium` 并产出铀矿与露头（且不丢钨矿）。
    #[test]
    fn generates_uranium_when_extended_ores_are_registered() {
        let mut reg = Registry::new();
        let base = Palette::register(&mut reg).unwrap();
        let ext = mw_worldgen::palette_ore::ExtendedOres::register_missing(&mut reg).unwrap();
        let uranium = ext.get("ore_uranium").unwrap();
        let tungsten = base.outer.block("ore_tungsten").unwrap();
        let p = base.with_extended_ores(ext);
        let gen = far_world(7, p).unwrap();
        let mut u_cells = 0usize;
        let mut w_cells = 0usize;
        for cx in (-16..=16).step_by(2) {
            for cz in (-16..=16).step_by(2) {
                for y in 0..2 {
                    let pos = ChunkPos::new(coord(cx), y, coord(cz));
                    for (_, b) in gen.chunk(pos).iter() {
                        u_cells += usize::from(b == uranium);
                        w_cells += usize::from(b == tungsten);
                    }
                }
            }
        }
        assert!(u_cells > 50, "铀矿 {u_cells}");
        assert!(w_cells > 50, "钨矿 {w_cells}");

        // 仅登记 `ore_uranium`（无 `outcrop_uranium`）时也须通过矿表校验并正常生成（对应 `live_voyage`）。
        let mut reg_only = Registry::new();
        let base_only = Palette::register(&mut reg_only).unwrap();
        let u_only = reg_only
            .register(mw_world::BlockDef::solid("base:ore_uranium", 1))
            .unwrap();
        let ext_only = mw_worldgen::palette_ore::ExtendedOres::from_registry(&reg_only);
        assert!(ext_only.get("outcrop_uranium").is_none());
        let gen_only = far_world(7, base_only.with_extended_ores(ext_only)).unwrap();
        let mut hit = 0usize;
        for cx in (-16..=16).step_by(2) {
            for cz in (-16..=16).step_by(2) {
                for y in 0..2 {
                    hit += gen_only
                        .chunk(ChunkPos::new(coord(cx), y, coord(cz)))
                        .iter()
                        .filter(|&(_, b)| b == u_only)
                        .count();
                }
            }
        }
        assert!(hit > 50, "仅登记铀矿时未生成 {hit}");
    }

    /// 不开玩法包的服务端只有底座方块，三个外域都要能造出来。
    #[test]
    fn outer_worlds_build_with_base_blocks_only() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        for make in [near_world, far_world, deep_world] {
            make(7, p.clone()).unwrap();
        }
    }
}
