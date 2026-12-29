use crate::content_lines::LineParts;
use crate::content_recipes::machine_recipes;
use crate::data::*;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_machine::{
    CableKind, Factory, FluidFuel, FluidIo, FuelSpec, GeneratorKind, MachineKind, Mode, Recipe,
    StorageKind,
};
use mw_power::ChargeMode;
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;
mod from_def;

pub const TIER1_JSON: &str = include_str!("../data/tier1.json");
/// Fluid machines and recipes of the first chemistry step.
pub const CHEM1_JSON: &str = include_str!("../data/chem1.json");

/// Fluid recipe ids start here so they never meet item recipe ids of a station.
pub(crate) const FLUID_RECIPE_BASE: u32 = 100_000;
/// 机器壳化工配方的编号起点，与一档化工配方的编号段错开。
pub(crate) const SHELL_FLUID_RECIPE_BASE: u32 = 110_000;
/// 电力分片流体配方（锅炉）的编号起点。
pub(crate) const POWER_FLUID_RECIPE_BASE: u32 = 120_000;
/// 机器壳行为映射（`shell_machines.json`）自带的流体配方编号起点，如混合机的浆料。
pub(crate) const SHELL_MACHINE_FLUID_RECIPE_BASE: u32 = 130_000;

/// Energy per unit, in milliunits.
const MILLI: u64 = 1000;

#[derive(Debug, PartialEq, Eq)]
pub struct ContentError(pub String);

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub(crate) fn err<T>(msg: String) -> Result<T, ContentError> {
    Err(ContentError(msg))
}

/// Resolved first-tier content, ready to register on a [`Factory`].
pub struct Content {
    cables: Vec<(BlockId, CableKind)>,
    pub(crate) generators: Vec<(BlockId, GeneratorKind)>,
    pub(crate) transformers: Vec<(BlockId, u8)>,
    pub(crate) lines: LineParts,
    pub(crate) bus: Vec<(BlockId, mw_machine::BusBlock)>,
    pub(crate) liquids: Vec<BlockId>,
    /// 水渠方块和它是否衬砌。
    pub(crate) races: Vec<(BlockId, mw_machine::RaceBlock)>,
    pub(crate) drought: Option<mw_machine::Drought>,
    pub(crate) heat_sources: Vec<BlockId>,
    /// Natural steam vents, when the block table has them.
    pub(crate) vents: Vec<BlockId>,
    pub(crate) manual: Vec<(BlockId, u64)>,
    pub(crate) fluid_generators: Vec<(BlockId, GeneratorKind, FluidFuel)>,
    /// Fluid generators that drive shafts instead of feeding cables.
    pub(crate) shaft_engines: Vec<BlockId>,
    storages: Vec<(BlockId, StorageKind)>,
    pub(crate) machines: Vec<(BlockId, MachineKind)>,
    pub(crate) warmups: Vec<(BlockId, u64)>,
    /// 带流体的研究配方：配方键和机器里的配方号。
    pub(crate) labs: std::collections::BTreeSet<(String, u32)>,
    /// 机器方块里要拉开距离的配方。
    pub(crate) standoffs: Vec<(BlockId, mw_machine::Standoff)>,
    pub(crate) heat_links: Vec<(BlockId, std::collections::BTreeSet<u32>)>,
    /// 机器方块的换产清洗表。
    pub(crate) flushes: Vec<(BlockId, std::collections::BTreeMap<u32, u64>)>,
    pub(crate) bulks: Vec<(BlockId, u32)>,
    pub(crate) world_inputs: Vec<(BlockId, mw_machine::WorldInput)>,
    pub(crate) controlled: Vec<BlockId>,
    pub(crate) outfalls: Vec<BlockId>,
    pub(crate) recipes: BTreeMap<BlockId, Vec<Recipe>>,
    fluids: &'static [String],
    pub(crate) skipped: Vec<String>,
    pub(crate) unmade: Vec<String>,
}

impl Content {
    /// 带流体的研究配方，见 [`crate::shard_items::research_recipe_ids`]。
    pub fn labs(&self) -> impl Iterator<Item = &(String, u32)> {
        self.labs.iter()
    }

    pub fn load(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        Self::from_json(TIER1_JSON, items, recipes, blocks)
    }

    /// The chemistry step: pump, electrolyzer and still. Install it next to [`Content::load`].
    pub fn load_chem(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        Self::from_json(CHEM1_JSON, items, recipes, blocks)
    }

    /// Key of a fluid id (1-based, as in [`Self::fluid_id`]).
    pub fn fluid_key(&self, id: u32) -> Option<&str> {
        self.fluids
            .get((id as usize).checked_sub(1)?)
            .map(String::as_str)
    }

    /// Fluid id for a key, if this content defines it.
    pub fn fluid_id(&self, key: &str) -> Option<u32> {
        crate::fluids::id_in(self.fluids, key).ok()
    }

    pub fn from_json(
        text: &str,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let d: Tier1 = serde_json::from_str(text).map_err(|e| ContentError(e.to_string()))?;
        Self::from_def(d, items, recipes, blocks, FLUID_RECIPE_BASE)
    }
}
