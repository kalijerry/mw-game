//! 从 `generators` 拆出：`region`。

use super::*;

pub(super) fn region(
    seed: i64,
    palette: Palette,
    t: &RegionTable,
    blocks: &Registry,
) -> Result<WorldGen, String> {
    let lookup = |name: &str| blocks.lookup(&format!("base:{name}"));
    let id = |key: &str| lookup(key).ok_or_else(|| format!("区域缺失方块 {key}"));
    if t.region == "reef" {
        let blocks = IslandBlocks {
            rock: [
                id("reef_crystal_rock")?,
                id("reef_slag_rock")?,
                id("reef_tundra_soil")?,
            ],
            soil: [
                id("reef_crystal_rock")?,
                id("reef_slag_rock")?,
                id("reef_tundra_soil")?,
            ],
            core: [
                id("reef_core_crystal")?,
                id("reef_core_slag")?,
                id("reef_core_tundra")?,
            ],
            cluster: [
                id("ore_reef_crystal")?,
                id("ore_reef_slag")?,
                id("ore_root_11")?,
            ],
            specialty: [
                id("specialty_reef_crystal")?,
                id("specialty_reef_slag")?,
                id("specialty_reef_tundra")?,
            ],
            ore: [
                id("ore_reef_crystal")?,
                id("ore_reef_slag")?,
                id("ore_root_11")?,
            ],
            outcrop: [
                Some(id("outcrop_reef_crystal")?),
                Some(id("outcrop_reef_slag")?),
                None,
            ],
        };
        return Ok(island_worldgen(
            seed,
            palette,
            IslandStage {
                cfg: Default::default(),
                blocks,
            },
        ));
    }
    let mut g = WorldGen::standard(seed, palette);
    if t.region == "belt" {
        let stage = ClumpStage::from_table(
            t,
            id("clump_crust")?,
            id("clump_rock")?,
            [
                id("clump_ore_a")?,
                id("clump_ore_b")?,
                id("clump_ore_c")?,
                id("clump_ore_d")?,
            ],
        )
        .map_err(|e| e.to_string())?;
        g.stages = vec![Box::new(stage)];
        return Ok(g);
    }
    g.deposits = Box::new(RegionDeposits::standard(t, &lookup).map_err(|e| e.to_string())?);
    g.stages
        .retain(|s| !matches!(s.name(), "scatter" | "rare-ores"));
    if t.scatter.is_some() {
        let stage = ScatterStage::from_table(t, id(&format!("ore_scatter_{}", t.region))?)
            .map_err(|e| e.to_string())?;
        g.insert_after("ores", Box::new(stage));
    }
    if t.region == "home" {
        let late = late_blocks(blocks)?;
        g.insert_after("lava", Box::new(LateCaveStage::new(late)));
        g.insert_after("cave-flora", Box::new(LateTerrainStage::new(late)));
        let blocks = RuinBlocks {
            air: AIR,
            brick: id("ruin_brick")?,
            brick_cracked: id("ruin_brick_cracked")?,
            floor: id("ruin_floor")?,
            pillar: id("ruin_pillar")?,
            stair: id("ruin_stair")?,
            chest: id("ruin_chest")?,
            marker: id("ruin_marker")?,
            doors: [
                id("ruin_door_t1")?,
                id("ruin_door_t2")?,
                id("ruin_door_t3")?,
            ],
            hidden_door: id("ruin_hidden_door")?,
            archives: [
                id("ruin_archive")?,
                id("ruin_archive_far")?,
                id("ruin_archive_deep")?,
            ],
        };
        g.stages.push(Box::new(RuinStage {
            cfg: Default::default(),
            blocks,
        }));
    }
    Ok(g)
}
