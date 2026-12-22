//! 压板线三种部件的方块、物品和配方（数量全部暂定）。成线规则见 [`mw_machine::press_line`]。

use crate::shard_items::{energy_for, station_balance, PROVISIONAL_PREFIX};
use mw_items::{Catalog, DataError};
use mw_machine::machine_bodies::register_machine;
use mw_machine::press_line::PART_KEYS;
use mw_world::{BlockId, BlockRegistry, Registry, TextureLayout};
use serde_json::json;

/// 装配工位。
const STATION: &str = "assembler";
/// 名字和配料，顺序同 [`PART_KEYS`]：加装机架、加热炉、卷取机。
const PARTS: [(&str, [(&str, u32); 4]); 3] = [
    (
        "压板线机架",
        [
            ("press_t4", 1),
            ("iron_plate", 16),
            ("gear", 8),
            ("circuit", 4),
        ],
    ),
    (
        "压板线加热炉",
        [
            ("furnace", 4),
            ("iron_plate", 16),
            ("gear", 2),
            ("circuit", 4),
        ],
    ),
    (
        "压板线卷取机",
        [
            ("lathe_t3", 1),
            ("iron_plate", 12),
            ("gear", 8),
            ("circuit", 2),
        ],
    ),
];

/// 登记三种部件的方块，已有的跳过，返回新编号（朝北的那个）。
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

/// 追加三种部件的物品和装配配方；配料须已在表里。
pub fn append_press_line(catalog: &mut Catalog) -> Result<(), DataError> {
    let items: Vec<_> = PART_KEYS
        .iter()
        .zip(PARTS)
        .map(|(key, (name, _))| {
            json!({"key": key, "name": name, "category": "device", "max_stack": 64,
                   "color": 14_212_328})
        })
        .collect();
    let recipes: Vec<_> = station_balance(STATION)
        .into_iter()
        .flat_map(|b| {
            PART_KEYS.iter().zip(PARTS).map(move |(key, (_, inputs))| {
                json!({
                    "id": format!("{PROVISIONAL_PREFIX}line_{key}"),
                    "station": STATION,
                    "output": {"item": key, "count": 1},
                    "inputs": inputs.map(|(k, n)| json!({"item": k, "count": n})),
                    "time_ms": b.default_ms,
                    "energy": energy_for(b, b.default_ms),
                })
            })
        })
        .collect();
    catalog.append(
        &json!({ "items": items }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )
}
