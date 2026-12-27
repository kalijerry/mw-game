//! Shape of `data/tier1.json`. Names only: blocks and items are resolved on load.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Tier1 {
    #[serde(default)]
    pub fluid_recipes: Vec<FluidRecipeDef>,
    #[serde(default)]
    pub cables: Vec<CableDef>,
    #[serde(default)]
    pub generators: Vec<GeneratorDef>,
    /// Blocks that count as flowing liquid for terrain-driven generators.
    #[serde(default)]
    pub liquids: Vec<String>,
    /// Blocks a geothermal well draws heat from.
    #[serde(default)]
    pub heat_sources: Vec<String>,
    /// 土渠方块。
    #[serde(default)]
    pub earth_races: Vec<String>,
    /// 衬砌水渠方块。
    #[serde(default)]
    pub lined_races: Vec<String>,
    /// 蓄水池方块。
    #[serde(default)]
    pub reservoirs: Vec<String>,
    /// 枯水规则；不写就没有枯水。
    #[serde(default)]
    pub drought: Option<DroughtDef>,
    #[serde(default)]
    pub fluid_generators: Vec<FluidGeneratorDef>,
    #[serde(default)]
    pub transformers: Vec<TransformerDef>,
    /// Single-machine motor blocks.
    #[serde(default)]
    pub motors: Vec<MotorDef>,
    /// Machines that need a motor of at least this insulation class beside them.
    #[serde(default)]
    pub hot_machines: Vec<HotMachineDef>,
    /// Plating and anodising baths.
    #[serde(default)]
    pub baths: Vec<BathDef>,
    /// Tanks and hoists that make up the line around a bath.
    #[serde(default)]
    pub bath_parts: Vec<BathPartDef>,
    /// Machine tools whose shop layout matters.
    #[serde(default)]
    pub tools: Vec<ToolDef>,
    /// One-way valve blocks.
    #[serde(default)]
    pub diodes: Vec<String>,
    /// Blocks that carry rotation from a water wheel or wind hub.
    #[serde(default)]
    pub shafts: Vec<String>,
    #[serde(default)]
    pub gearboxes: Vec<String>,
    #[serde(default)]
    pub bus: Vec<BusDef>,
    /// Converter cabinets and harmonic filters.
    #[serde(default)]
    pub converters: Vec<ConverterDef>,
    #[serde(default)]
    pub storages: Vec<StorageDef>,
    #[serde(default)]
    pub machines: Vec<MachineDef>,
}

#[derive(Deserialize)]
pub struct ConverterDef {
    pub block: String,
    /// `rectifier_silicon`, `rectifier_carbide`, `drive` or `filter`.
    pub kind: String,
}

#[derive(Deserialize)]
pub struct CableDef {
    pub block: String,
    pub tier: u8,
    /// Units per second.
    pub capacity: u64,
    /// A line switch: a cable that can be opened and closed by hand.
    #[serde(default)]
    pub switch: bool,
    /// A line switch that also opens when its grid stays short.
    #[serde(default)]
    pub breaker: bool,
    /// An in-line grid meter: a cable whose window shows the power passing through.
    #[serde(default)]
    pub meter: bool,
}

/// A generator that burns fluid from its own input tank, fed by pipes.
#[derive(Deserialize)]
pub struct FluidGeneratorDef {
    pub block: String,
    pub tier: u8,
    pub width: u8,
    pub max_output: u64,
    pub priority: u8,
    /// Tank size in millilitres.
    pub tank_ml: u32,
    /// Fluid key to milliunits of energy per millilitre.
    pub fuels: BTreeMap<String, u64>,
    /// Second input tank: drawn alongside the fuel (fuel cells).
    #[serde(default)]
    pub oxidizer: Option<ReagentDef>,
    /// First output tank: filled as the fuel burns (fuel cells make water).
    #[serde(default)]
    pub product: Option<ReagentDef>,
    /// Size of the output tank in millilitres; needed with `product`.
    #[serde(default)]
    pub out_ml: u32,
    /// Turns drive shafts and never feeds a cable (steam engines).
    #[serde(default)]
    pub shaft: bool,
}

/// A fluid taken or made per millilitre of fuel, in thousandths of a millilitre.
#[derive(Deserialize)]
pub struct ReagentDef {
    pub fluid: String,
    pub permille: u64,
    /// A product only: drop what the tank cannot take instead of stopping.
    #[serde(default)]
    pub vent: bool,
}

/// A motor that speeds up the one machine it touches by `pct` percent.
#[derive(Deserialize)]
pub struct MotorDef {
    pub block: String,
    pub pct: u32,
    pub class: u8,
}

/// The lowest motor insulation class that works beside `block`.
#[derive(Deserialize)]
pub struct HotMachineDef {
    pub block: String,
    pub class: u8,
}

/// A bath at the middle of a plating line; `seal` if its parts are sealed afterwards.
#[derive(Deserialize)]
pub struct BathDef {
    pub block: String,
    pub seal: bool,
}

/// One station of a plating line: `degrease`, `pickle`, `rinse`, `seal` or `hoist`.
#[derive(Deserialize)]
pub struct BathPartDef {
    pub block: String,
    pub part: String,
}

/// A machine tool: `lathe`, `mill`, `drill` or `grinder`.
#[derive(Deserialize)]
pub struct ToolDef {
    pub block: String,
    pub kind: String,
}

/// A block that joins cables of `high_tier` and the tier below.
#[derive(Deserialize)]
pub struct TransformerDef {
    pub block: String,
    pub high_tier: u8,
}

/// A busbar line (`line`), relay tower (`relay`), terminal (`terminal`) or
/// remote station (`remote`). Lines and relays carry `capacity` units per
/// second; a terminal joins a segment of `tier`.
#[derive(Deserialize)]
pub struct BusDef {
    pub block: String,
    pub kind: String,
    #[serde(default)]
    pub capacity: u64,
    #[serde(default)]
    pub tier: u8,
}

#[derive(Deserialize)]
pub struct FuelDef {
    pub tank_units: u64,
    /// Item key to units of energy per item.
    pub items: BTreeMap<String, u64>,
}

#[derive(Deserialize)]
pub struct GeneratorDef {
    pub block: String,
    pub tier: u8,
    pub width: u8,
    pub max_output: u64,
    pub priority: u8,
    pub fuel: Option<FuelDef>,
    /// `"sun"` for a panel whose output follows the day, `"flow:N/D"` for a wheel
    /// that gives N/D units per liquid cell around it.
    #[serde(default)]
    pub free: Option<String>,
    /// Units one hand turn adds to the buffer; set for hand-turned generators.
    #[serde(default)]
    pub turn_units: Option<u64>,
}

#[derive(Deserialize)]
pub struct StorageDef {
    pub block: String,
    pub tier: u8,
    pub width: u8,
    pub capacity_units: u64,
    pub leak: u64,
    /// `free_only` or `any`.
    pub charge: String,
    pub priority: u8,
}

#[derive(Deserialize)]
pub struct MachineDef {
    pub block: String,
    /// Recipes with this station key run in the machine.
    pub station: String,
    /// Further stations whose item recipes also run here (a parallel-structure
    /// controller covers several processes with one set of ports).
    #[serde(default)]
    pub also: Vec<String>,
    pub tier: u8,
    pub slots: usize,
    pub width: u8,
    pub input_cap: u32,
    pub output_cap: u32,
    #[serde(default)]
    pub tanks_in: Vec<u32>,
    #[serde(default)]
    pub tanks_out: Vec<u32>,
    /// 冷启动要多烧的毫秒数（小锅炉升温），没写就没有升温。
    #[serde(default)]
    pub warmup_ms: u64,
    /// 一批并几份配方（`Machine::set_bulk`），没写就是一份。
    #[serde(default)]
    pub bulk: u32,
    /// 运行所需的世界条件（`water_surface` 或 `daylight`），没写则不限。
    #[serde(default)]
    pub world_input: Option<String>,
    /// 是否为手动/信号控制的阀门（默认关闭；暂定待平衡）。
    #[serde(default)]
    pub controlled: bool,
    /// 是否是往海里排水的口；取水口离它太近抽不到干净海水。
    #[serde(default)]
    pub outfall: bool,
}

/// A recipe on fluids. Millilitres in and out; the machine's station key picks the
/// machine. Energy is for the whole batch, in units, and must be whole power.
#[derive(Deserialize)]
pub struct FluidRecipeDef {
    pub key: String,
    pub station: String,
    /// 最低设备档位；同工位低于此档的机器不接这条配方。
    #[serde(default)]
    pub min_tier: u8,
    pub inputs: Vec<(String, u32)>,
    pub outputs: Vec<(String, u32)>,
    /// Items the batch also takes (a boiler's fuel), by item key.
    #[serde(default)]
    pub items: Vec<(String, u32)>,
    pub time_ms: u32,
    pub energy: u32,
    /// Items the batch also makes (a caster's ingots, plates and gears), by item key.
    #[serde(default)]
    pub item_outputs: Vec<(String, u32)>,
    /// Outputs come out of the ground; the world's source gate limits them.
    #[serde(default)]
    pub source: bool,
    /// 换产清洗毫秒数；非零表示这条配方会在设备里留残料，换别的同类配方后开它要多洗这么久。
    #[serde(default)]
    pub flush_ms: u32,
    /// 要和别的机器拉开距离、中间隔土堤才能开工。
    #[serde(default)]
    pub standoff: bool,
    /// `true` 只在恒温时做，`false` 只在附近有热源时做（降级做法）。
    pub steady: Option<bool>,
    /// 挨着指定邻居时工时缩到四分之三，认哪种见 `HeatLinkSite`。
    #[serde(default)]
    pub heat_linked: bool,
}

/// 水渠的枯水规则（数值暂定）；`percent` 写 100 等于关掉。
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct DroughtDef {
    pub after_minutes: u64,
    pub pond_minutes: u64,
    pub max_ponds: u64,
    pub percent: u64,
}
