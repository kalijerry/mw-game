//! 一座木蜂箱、一格成年家畜栏与生物模拟舱，共用按件预留的产物仓。
//! `queen field shade` 放入母蜂和雄蜂，`adult dairy|fleece|fowl` 入栏，`feed 微份` 补饲料。
//! `pod 功率 补充培养基微份` 接入骨行者档案，`take 物品名 件数` 取货，`capacity 件数` 调容量。
//! 饲料和培养基每份均为 120 微份。库位在开工时预留，停电保留已支付的模拟周期。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod apiary;
mod around;
mod coords;
mod frames;
mod herds;
pub mod host;
mod hosted;
mod hosted_world;
mod individual;
mod io;
mod livestock;
mod pasture;
mod pasture_save;
mod persist;
mod site;
mod snapshot;
mod specimens;
mod wild;
mod yield_rules;
pub use apiary::{Apiary, ApiaryReadout};
pub use around::{NEAR_BLOCKS, NEAR_RADIUS, SCAN_MS};
pub use frames::{Fitted, Frames};
pub use herds::{herd_species, Herds, MAX_ACTIVE_WILD};
pub use hosted::{
    ApiarySite, ApiarySitesModule, ApiarySnapshot, APIARY_SITES_ID, INDUSTRIAL_BLOCK, WOOD_BLOCK,
};
pub use individual::{bee_from_item, bee_item, DRONE_ITEM, QUEEN_ITEM};
pub use livestock::{
    AnimalRecord, AnimalStatus, AnimalUse, Livestock, BREED_COOLDOWN_MS, BREED_RADIUS_MM,
    DIRECT_JUVENILE_MS, EGG_LAY_INTERVAL_MS, LOVE_DURATION_MS, MILK_COOLDOWN_MS, SHEAR_COOLDOWN_MS,
    SHEAR_YIELD,
};
pub use mw_husbandry::{bee_genome_bytes, bee_genome_from_hex, bee_mutations, bee_schema};
pub use site::Site;
pub use snapshot::HusbandrySnapshot;
mod system;
pub use host::{PastureHost, PenPos, Stray};
use mw_husbandry::{AnimalDef, Archive, BeeRules, Drop, Hive, Pen, Pod, PodDef, Trough};
use mw_runtime::{BuildError, Builder, Module};
pub use pasture::{
    pasture_defs, species_index, Pasture, PenEntry, BIND_RADIUS_MM, FODDER, FODDER_UNIT_MICRO,
    PASTURE_SPECIES, PEN_CELLS,
};
use std::{collections::BTreeMap, sync::Arc};
pub use system::{HusbandrySystem, Produced};
pub use wild::{wild_bees, wild_hive_species, WILD_HIVES};
pub use yield_rules::{
    check_ore_comb_budget, comb_candidates, comb_species, fence_capacity, min_energy_per_share,
    ore_comb_cycle_capped, pen_wild_herd, sampled_archive, settle_comb_mutation,
    settle_ethanol_micro, sim_pod_def, CombCond, CombOrigin, CombSite, CombSpecies, Dominance,
    HusbandryMilestone, LivestockKind, Mods, CELLS_PER_ADULT, COMB_TABLE, DAIRY_CYCLE_MS,
    ETHANOL_MICRO_PER_QUARTER, ETHANOL_MICRO_PER_SHARE, FINES_CAP_ITEMS, FLEECE_CYCLE_MS,
    FOWL_CYCLE_MS, MIN_FUNCTIONAL_BEES, NEARBY_RADIUS, POD_CYCLE_MS, POD_MEDIUM_MICRO,
    POD_POWER_PER_S, PORTION_MICRO,
};

/// 系统、模块与存档域标识。
pub const HUSBANDRY_ID: &str = "base:husbandry";
/// 从世界种子与生物表初始化。
pub struct HusbandryModule;

struct Rules {
    bees: BeeRules,
    animals: Vec<AnimalDef>,
    archive: Archive,
    pod: PodDef,
}
impl Rules {
    fn new() -> Result<Self, BuildError> {
        let bees = BeeRules::from_json(mw_husbandry::BEE_DATA).map_err(BuildError::Invalid)?;
        let animals = [
            (LivestockKind::Dairy, None),
            (LivestockKind::Fleece, None),
            (LivestockKind::Fowl, Some("base:produce_wheat")),
        ]
        .into_iter()
        .map(|(kind, feed_override)| {
            let mut def = kind.def(600_000, 1_200_000);
            if let Some(feed) = feed_override {
                def.feed_item = feed.into();
            }
            def
        })
        .collect::<Vec<_>>();
        let archive = Archive {
            id: "base:bone_walker".into(),
            drops: [
                ("base:bone_shard", 1500, true),
                ("base:silk_thread", 600, true),
                ("base:bone_crown", 1000, false),
            ]
            .map(|(item, rate_milli, simulable)| Drop {
                item: item.into(),
                rate_milli,
                simulable,
            })
            .to_vec(),
        };
        let mut pod = sim_pod_def();
        pod.medium_item = "base:medium".into();
        Ok(Self {
            bees,
            animals,
            archive,
            pod,
        })
    }
}

impl HusbandryModule {
    /// 构造空场地。每种物品只在收集或取出时改变库存。
    pub fn system(seed: u64) -> Result<HusbandrySystem, BuildError> {
        Ok(HusbandrySystem {
            rules: Arc::new(Rules::new()?),
            now: 0,
            house: Hive::wood(1, seed),
            pod: Pod::new(),
            pen: Pen::new(4),
            trough: Trough::default(),
            adult: None,
            next_pen: None,
            offspring: vec![],
            power: 0,
            medium: 0,
            progress: 0,
            energy: 0,
            capacity: 512,
            free: 512,
            outputs: BTreeMap::new(),
            pod_stalled: false,
            hive_stalled: false,
            pasture: Pasture::new(),
            site: Site::default(),
            apiary: Apiary::new(seed),
            frames: Frames::default(),
            herds: Herds::default(),
        })
    }
}
impl Module for HusbandryModule {
    fn id(&self) -> &'static str {
        HUSBANDRY_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let s = Self::system(b.seed())?;
        let reg = b.registry();
        for kind in ["entity", "block", "item"] {
            reg.kind(kind);
        }
        reg.ids(
            "block",
            [
                "base:apiary_wood",
                "base:trough",
                "base:pen_fence",
                "base:sim_pod_t4",
            ]
            .map(String::from),
        )?;
        reg.ids("entity", s.rules.animals.iter().map(|a| a.id.clone()))?;
        reg.ids(
            "item",
            [
                "base:creature_archive",
                "base:bee_princess",
                "base:bee_drone",
                "base:bee_queen",
            ]
            .map(String::from),
        )?;
        b.system(s)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "husbandry",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["husbandry"],
    domains: &[HUSBANDRY_ID],
};
