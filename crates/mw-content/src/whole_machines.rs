//! 整件放下的大型设备：每个主题一张“编号、名字、配料”的表，登记成方块、物品和配方。
//!
//! 加一个主题：写一个 `主题_items.rs`，导出 `TOPIC`，在 [`TOPICS`] 按名字加一行。
//! 方块、物品、配方、玩法包、资源包外观和数量测试都从这张总表读，不用另外登记。

use crate::shard_items::{assembled_cost, PROVISIONAL_PREFIX, STEP_MS};
use mw_items::{Catalog, DataError};
use mw_machine::machine_bodies::register_machine;
use mw_world::{BlockId, BlockRegistry, Registry, TextureLayout};
use serde_json::{json, Value};

/// 全部主题，按模块名排序，一行一个；先后就是登记顺序。
const TOPICS: &[Topic] = &[
    crate::additive_items::TOPIC,
    crate::ceramic_items::TOPIC,
    crate::aircraft_items::TOPIC,
    crate::antimatter_items::TOPIC,
    crate::bio_items::TOPIC,
    crate::cement_items::TOPIC,
    crate::chip_sort_items::TOPIC,
    crate::textile_mill_items::TOPIC,
    crate::coke_items::TOPIC,
    crate::cold_items::TOPIC,
    crate::crystal_items::TOPIC,
    crate::contract_items::TOPIC,
    crate::composite_items::TOPIC,
    crate::paper_items::TOPIC,
    crate::steam_water_items::TOPIC,
    crate::tape_items::TOPIC,
    crate::copperworks_items::TOPIC,
    crate::datacenter_items::TOPIC,
    crate::beam_items::TOPIC,
    crate::rf_items::TOPIC,
    crate::display_items::TOPIC,
    crate::disposal_items::TOPIC,
    crate::era_device_items::TOPIC,
    crate::extraction_items::TOPIC,
    crate::instrument_items::TOPIC,
    crate::gate_items::TOPIC,
    crate::gather_items::TOPIC,
    crate::giant_items::TOPIC,
    crate::haul_items::TOPIC,
    crate::isotope_items::TOPIC,
    crate::nanocarbon_items::TOPIC,
    crate::tether_items::TOPIC,
    crate::optics_items::TOPIC,
    crate::server_items::TOPIC,
    crate::orbit_station_items::TOPIC,
    crate::orbital_items::TOPIC,
    crate::park_items::TOPIC,
    crate::orbital_works_items::TOPIC,
    crate::launch_stack_items::TOPIC,
    crate::photovoltaic_items::TOPIC,
    crate::press_line_items::TOPIC,
    crate::process_items::TOPIC,
    crate::railway_items::TOPIC,
    crate::rare_earth_items::TOPIC,
    crate::refractory_items::TOPIC,
    crate::retrofit_items::TOPIC,
    crate::rig_stage_items::TOPIC,
    crate::robot_items::TOPIC,
    crate::reactor_material_items::TOPIC,
    crate::secondary_items::TOPIC,
    crate::rocket_items::TOPIC,
    crate::steelworks_items::TOPIC,
    crate::dense_works_items::TOPIC,
    crate::quantum_items::TOPIC,
    crate::superheavy_items::TOPIC,
    crate::timber_items::TOPIC,
    crate::seawater_items::TOPIC,
    crate::waterworks_items::TOPIC,
    crate::welding_items::TOPIC,
    crate::gridworks_items::TOPIC,
    crate::switchyard_items::TOPIC,
    crate::gridline_items::TOPIC,
    crate::driveline_items::TOPIC,
    crate::board_items::TOPIC,
];

/// 一个主题登记的东西。
pub(crate) struct Topic {
    /// 设备：有方块、物品和装配配方。
    pub machines: &'static [Entry],
    /// 厂内流转的中间料和成品：只有物品，由厂房工序产出。
    pub goods: &'static [Good],
    /// 成品送到别处的用法：装配机配方。配料里有 `goods`，所以跟着主题一起登记。
    pub uses: &'static [Use],
}

/// 中间料或成品：编号、中文名、颜色。
pub(crate) type Good = (&'static str, &'static str, u32);

/// 一条用法：编号后缀、产物与件数、配料。
pub(crate) type Use = (
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

/// 用法配方的工时，毫秒。
const USE_MS: u64 = 4_000;

/// 装配工位。
const STATION: &str = "assembler";

/// 一台大型设备：方块名（不带 `base:`）、中文名、配料。件数为零的配料不写进配方。
pub(crate) type Entry = (&'static str, &'static str, &'static [(&'static str, u32)]);

fn machines() -> impl Iterator<Item = &'static Entry> {
    TOPICS.iter().flat_map(|t| t.machines)
}

/// 全部设备的方块名，不带 `base:`，按登记顺序。
pub fn machine_keys() -> impl Iterator<Item = &'static str> {
    machines().map(|m| m.0)
}

/// 全部中间料和成品的键。它们没有合成配方。
pub fn goods_keys() -> impl Iterator<Item = &'static str> {
    TOPICS.iter().flat_map(|t| t.goods).map(|g| g.0)
}

/// 登记全部设备的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for key in machine_keys() {
        let id = format!("base:{key}");
        if reg.lookup(&id).is_none() {
            let mut def = slots.solid(&id, TextureLayout::Cube)?;
            def.usable = true;
            ids.push(register_machine(reg, def)?);
        }
    }
    Ok(ids)
}

/// 只追加中间料和成品。核对工序用的物品表（[`crate::default_items_with`]）要它。
pub(crate) fn append_goods(catalog: &mut Catalog) -> Result<(), DataError> {
    // 铜箔随整厂物料登记，单机板材配方也在这一阶段接入。
    let data = include_str!("board_process.json");
    let boards: Vec<Value> = serde_json::from_str(data).expect("电路板与过滤耗材配方");
    let goods = TOPICS.iter().flat_map(|t| t.goods);
    let items = goods.map(|(key, name, color)| {
        let mut item = json!({
            "key": key, "name": name, "category": "material", "max_stack": 64, "color": color
        });
        if let Some(icon) = crate::board_items::water_icon(key) {
            item["icon"] = json!(icon);
        }
        item
    });
    catalog.append(
        &json!({ "items": items.collect::<Vec<_>>() }).to_string(),
        &json!({ "recipes": boards }).to_string(),
    )
}

/// 追加全部中间料、成品，设备的物品和装配配方，以及成品的用法；配料须已在表里。
/// 工时按信息时代（五档）机器的装配成本。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    append_goods(catalog)?;
    let items = machines().map(|(key, name, _)| {
        json!({"key": key, "name": name, "category": "device", "max_stack": 64,
               "color": 14_212_328})
    });
    let time_ms = assembled_cost(5).time_ms;
    let built = machines().map(|(key, _, inputs)| recipe(key, (key, 1), inputs, time_ms));
    let uses = TOPICS.iter().flat_map(|t| t.uses);
    let uses = uses.map(|&(id, made, inputs)| recipe(id, made, inputs, USE_MS));
    let recipes = built.chain(uses);
    let (items, recipes): (Vec<_>, Vec<_>) = (items.collect(), recipes.collect());
    catalog.append(
        &json!({ "items": items }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )
}

/// 装配机里的一条配方，编号带 `line_`。
fn recipe(id: &str, made: (&str, u32), inputs: &[(&str, u32)], time_ms: u64) -> Value {
    json!({
        "id": format!("{PROVISIONAL_PREFIX}line_{id}"),
        "station": STATION,
        "output": {"item": made.0, "count": made.1},
        "inputs": inputs.iter().filter(|(_, n)| *n > 0).map(|(k, n)| json!({"item": k, "count": n})).collect::<Vec<_>>(),
        "time_ms": time_ms,
        "energy": time_ms / STEP_MS,
    })
}

/// 三样通用配料：钛板、钛齿轮、五档控制板。
pub(crate) const fn parts(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_titanium", plates),
        ("gear_titanium", gears),
        ("control_board_t5", boards),
    ]
}

/// 装配机每种料最多收这么多件，超过的配方永远开不了工。
const MOST: u32 = 64;

/// 六档设备的配料：四分之一的板和齿轮换成钨，控制板用六档。
pub(crate) const fn parts_t6(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 6] {
    high_parts(
        ["plate_tungsten", "gear_tungsten", "control_board_t6"],
        plates,
        gears,
        boards,
    )
}

/// 七档设备的配料：同六档的分法，换成铂和七档控制板。
pub(crate) const fn parts_t7(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 6] {
    high_parts(
        ["plate_platinum", "gear_platinum", "control_board_t7"],
        plates,
        gears,
        boards,
    )
}

/// 本档金属占四分之一（向上取整），其余仍是钛；钛板装不下的部分改用铝板。
const fn high_parts(
    [plate, gear, board]: [&'static str; 3],
    plates: u32,
    gears: u32,
    boards: u32,
) -> [(&'static str, u32); 6] {
    let (own_plates, own_gears) = (plates.div_ceil(4), gears.div_ceil(4));
    let rest = plates - own_plates;
    let titanium = if rest > MOST { MOST } else { rest };
    let overflow = if rest - titanium > MOST {
        MOST
    } else {
        rest - titanium
    };
    [
        (plate, own_plates),
        (gear, own_gears),
        (board, boards),
        ("plate_titanium", titanium),
        ("gear_titanium", gears - own_gears),
        ("plate_aluminum", overflow),
    ]
}
