//! 压板线四种部件的方块、物品和配方（数量全部暂定）。成线规则见 [`mw_machine::press_line`]。

use crate::shard_items::{assembled_cost, PROVISIONAL_PREFIX, STEP_MS};
use mw_items::{Catalog, DataError};
use mw_machine::machine_bodies::register_machine;
use mw_machine::press_line::PART_KEYS;
use mw_world::{BlockId, BlockRegistry, Registry, TextureLayout};
use serde_json::json;

/// 装配工位。
const STATION: &str = "assembler";
/// 名字和配料，顺序同 [`PART_KEYS`]：加装机架、加热炉、冷却段、卷取机。
const PARTS: [(&str, [(&str, u32); 3]); 4] = [
    ("压板线机架", parts(48, 24, 4)),
    ("压板线加热炉", parts(48, 16, 4)),
    ("压板线冷却段", parts(16, 6, 1)),
    ("压板线卷取机", parts(40, 20, 3)),
];

const fn parts(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_titanium", plates),
        ("gear_titanium", gears),
        ("control_board_t5", boards),
    ]
}

/// 登记四种部件的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_press_line_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for key in PART_KEYS {
        let id = format!("base:{key}");
        if reg.lookup(&id).is_none() {
            let mut def = slots.solid(&id, TextureLayout::Cube)?;
            def.usable = true;
            ids.push(register_machine(reg, def)?);
        }
    }
    Ok(ids)
}

/// 追加四种部件的物品和装配配方；配料须已在表里。
pub fn append_press_line(catalog: &mut Catalog) -> Result<(), DataError> {
    let items: Vec<_> = PART_KEYS
        .iter()
        .zip(PARTS)
        .map(|(key, (name, _))| {
            json!({"key": key, "name": name, "category": "device", "max_stack": 64,
                   "color": 14_212_328})
        })
        .collect();
    // 工时按五档机器的装配成本，五档就是压板线所在的信息时代。
    let time_ms = assembled_cost(5).time_ms;
    let recipes = PART_KEYS.iter().zip(PARTS).map(|(key, (_, inputs))| {
        json!({
            "id": format!("{PROVISIONAL_PREFIX}line_{key}"),
            "station": STATION,
            "output": {"item": key, "count": 1},
            "inputs": inputs.map(|(k, n)| json!({"item": k, "count": n})),
            "time_ms": time_ms,
            "energy": time_ms / STEP_MS,
        })
    });
    let recipes: Vec<_> = recipes.collect();
    catalog.append(
        &json!({ "items": items }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )
}
