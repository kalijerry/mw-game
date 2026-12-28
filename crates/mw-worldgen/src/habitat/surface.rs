//! 地表、树木、植物和岩层各在哪些生态。

use std::collections::{BTreeMap, BTreeSet};

use crate::climate::Biome;
use crate::decor::Flora;
use crate::decor_stage::{seagrass, shore_reeds, table};
use crate::hash::hash2;
use crate::palette::Palette;
use crate::tree_shapes::species;
use mw_world::{BlockId, BlockRegistry, Registry};

/// 长在世界的哪一层。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zone {
    /// 地表。
    Ground,
    /// 地表上的植物。
    Plant,
    /// 树。
    Tree,
    /// 水边或浅水底。
    Water,
    /// 地下的岩层。
    Rock,
}

/// 一种方块出现的层和生态。
#[derive(Clone, Debug)]
pub struct Growth {
    /// 层。
    pub zone: Zone,
    /// 生态。
    pub biomes: BTreeSet<Biome>,
}

/// 主世界地表一带各方块的分布，按方块名。
pub fn surface() -> Result<BTreeMap<String, Growth>, String> {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg)?;
    let mut out: BTreeMap<String, Growth> = BTreeMap::new();
    let mut add = |id: BlockId, zone: Zone, biome: Biome| {
        let Some(def) = reg.def(id) else { return };
        out.entry(def.name.clone())
            .or_insert_with(|| Growth {
                zone,
                biomes: BTreeSet::new(),
            })
            .biomes
            .insert(biome);
    };
    let d = &p.decor;
    for biome in Biome::ALL {
        let (top, filler) = biome.ground(&p);
        add(top, Zone::Ground, biome);
        if biome == Biome::Tundra {
            add(d.permafrost, Zone::Ground, biome);
            add(d.ice, Zone::Water, biome);
        } else {
            add(filler, Zone::Ground, biome);
        }
        if biome == Biome::Wetland {
            add(d.silt, Zone::Water, biome);
        } else {
            add(p.sand, Zone::Ground, biome);
        }
        add(d.clay, Zone::Water, biome);
        add(p.stone, Zone::Rock, biome);
        add(d.deep_stone, Zone::Rock, biome);
        let dry = matches!(biome, Biome::RedSand | Biome::Scrub | Biome::GravelFlat);
        add(
            if dry { d.sandstone } else { d.limestone },
            Zone::Rock,
            biome,
        );
        use Biome::*;
        if matches!(
            biome,
            Wetland | SteamForest | Highland | Riverbank | Redwood | Rainforest
        ) {
            add(d.moss_stone, Zone::Rock, biome);
        }
        for &(flora, weight) in table(biome) {
            if weight > 0 {
                add(d.flora(flora), Zone::Plant, biome);
            }
        }
        if shore_reeds(biome) > 0 {
            add(d.flora(Flora::Reed), Zone::Water, biome);
        }
        if seagrass(biome) > 0 {
            add(d.flora(Flora::Seagrass), Zone::Water, biome);
        }
        if biome == RedSand {
            add(d.cactus, Zone::Plant, biome);
            add(d.flora(Flora::CactusFlower), Zone::Plant, biome);
        }
        for (s, &home) in crate::specialty::SPECIALTIES.iter().enumerate() {
            if home == biome {
                add(p.specialty[s], Zone::Plant, biome);
            }
        }
        for (s, &(home, _)) in crate::specialty_wild::WILD.iter().enumerate() {
            if home == biome {
                add(p.wild[s], Zone::Plant, biome);
            }
        }
        if biome == SteamForest {
            add(p.vent, Zone::Ground, biome);
        }
        if biome.tree_permille() > 0 {
            let kinds: Vec<_> = (0..8192)
                .map(|n| species(biome, hash2(0, 0x501, n, -n)))
                .collect();
            for kind in kinds {
                let (log, leaves) = p.land.wood(kind, (p.log, p.leaves));
                add(log, Zone::Tree, biome);
                add(leaves, Zone::Tree, biome);
            }
        }
    }
    Ok(out)
}
