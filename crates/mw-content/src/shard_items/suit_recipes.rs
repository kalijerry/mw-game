//! 外域的配方：头盔和核心、三类防护件、设备适配件、环境表、补给包、回舱信号器，
//! 浮礁带的汲能器和栈桥板，以及航段燃料的装填。
//! 适配件是外域远行控制台的配料（见 `mw-voyage` 的配方表）。
//!
//! 物品来自外域环境分片，部件怎样生效见 `mw_voyage::protect`。
//! 数量与摆法是暂定值，编号带 `shardm_` 前缀。

use serde_json::{json, Map, Value};

use super::balance::PROVISIONAL_PREFIX;

type Row = (
    &'static str,
    u64,
    &'static [&'static str],
    &'static [(&'static str, &'static str)],
);

/// 外域的风化层、熔渣岩和真空尘压回圆石，就地有建材。
const FROM_GROUND: [&str; 5] = [
    "regolith_t1",
    "regolith_t2",
    "regolith_t3",
    "slag_rock",
    "vacuum_dust",
];

/// 外域采集料的另一条做法，产量更高：产物、件数、摆法、配料。
const FROM_HARVEST: &[Row] = &[
    (
        "mat_seal_gasket",
        6,
        &["HPH"],
        &[("H", "harvest_near_spore"), ("P", "cloth")],
    ),
    (
        "mat_insulating_foam",
        6,
        &["HCH"],
        &[("H", "harvest_near_rime"), ("C", "cloth")],
    ),
    (
        "mat_shield_lead_alloy",
        6,
        &["HAH"],
        &[("H", "harvest_far_slag"), ("A", "plate_aluminum")],
    ),
    (
        "suit_recharge_pack",
        4,
        &["AHA"],
        &[("A", "plate_aluminum"), ("H", "harvest_far_ash")],
    ),
    (
        "suit_recharge_pack",
        8,
        &["AHA", " H "],
        &[("A", "plate_aluminum"), ("H", "harvest_deep_glow")],
    ),
    (
        "mat_insulating_foam",
        8,
        &["HCH"],
        &[("H", "harvest_reef_crystal"), ("C", "cloth")],
    ),
    (
        "mat_seal_gasket",
        8,
        &["HPH"],
        &[("H", "harvest_reef_slag"), ("P", "cloth")],
    ),
    (
        "suit_recharge_pack",
        6,
        &["AHA"],
        &[("A", "plate_aluminum"), ("H", "harvest_reef_tundra")],
    ),
];

const AROUND: &[&str] = &[" M ", "MBM", " M "];

const ROWS: &[Row] = &[
    (
        "mat_seal_gasket",
        2,
        &["RPR"],
        &[("R", "coke"), ("P", "cloth")],
    ),
    (
        "mat_insulating_foam",
        2,
        &["RCR"],
        &[("R", "glass"), ("C", "cloth")],
    ),
    (
        "mat_shield_lead_alloy",
        2,
        &["LAL"],
        &[("L", "plate_titanium"), ("A", "plate_aluminum")],
    ),
    (
        "suit_core",
        1,
        &["CHC", "CBC"],
        &[
            ("C", "cloth"),
            ("H", "suit_helmet"),
            ("B", "control_board_t3"),
        ],
    ),
    (
        "suit_insulation",
        1,
        AROUND,
        &[("M", "mat_insulating_foam"), ("B", "cloth")],
    ),
    (
        "suit_seal",
        1,
        AROUND,
        &[("M", "mat_seal_gasket"), ("B", "cloth")],
    ),
    (
        "suit_shield_t1",
        1,
        AROUND,
        &[("M", "mat_shield_lead_alloy"), ("B", "cloth")],
    ),
    (
        "suit_shield_t2",
        1,
        AROUND,
        &[("M", "mat_reef_crystal"), ("B", "suit_shield_t1")],
    ),
    (
        "suit_shield_t3",
        1,
        AROUND,
        &[("M", "mat_iridium"), ("B", "suit_shield_t2")],
    ),
    (
        "adapter_insulation",
        1,
        AROUND,
        &[("M", "mat_insulating_foam"), ("B", "plate_aluminum")],
    ),
    (
        "adapter_sealed",
        1,
        AROUND,
        &[("M", "mat_seal_gasket"), ("B", "plate_aluminum")],
    ),
    (
        "adapter_shield_t1",
        1,
        AROUND,
        &[("M", "mat_shield_lead_alloy"), ("B", "plate_aluminum")],
    ),
    (
        "adapter_shield_t2",
        1,
        AROUND,
        &[("M", "mat_reef_slag"), ("B", "adapter_shield_t1")],
    ),
    (
        "suit_helmet",
        1,
        &["AGA", "A A"],
        &[("A", "plate_aluminum"), ("G", "glass")],
    ),
    (
        "suit_recharge_pack",
        2,
        &["ARA", "AKA"],
        &[("A", "plate_aluminum"), ("R", "cloth"), ("K", "coke")],
    ),
    (
        "suit_gauge",
        1,
        &["PGP", "PBP"],
        &[
            ("P", "plate_aluminum"),
            ("G", "glass"),
            ("B", "control_board_t2"),
        ],
    ),
    (
        "handheld_tap",
        1,
        &[" C ", "ABA", " A "],
        &[
            ("C", "copper_ingot"),
            ("A", "plate_aluminum"),
            ("B", "control_board_t3"),
        ],
    ),
    (
        "reef_bridge_plank",
        8,
        &["WWW", "A A"],
        &[("W", "plank"), ("A", "plate_aluminum")],
    ),
    // 装填航段燃料：一支顶 40 份，比直接烧这 6 块焦炭（12 份）划算得多。
    (
        "fuel_cell",
        1,
        &["CCC", "OPO", "CCC"],
        &[("C", "coke"), ("O", "oxidizer"), ("P", "plate_aluminum")],
    ),
    (
        "capsule_homing",
        1,
        &[" T ", "TBT"],
        &[("T", "plate_titanium"), ("B", "control_board_t4")],
    ),
];

/// 防护服配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub fn suit_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let base = ROWS.iter().map(|row| (String::new(), row));
    // 同一产物有两条配方，编号带上采集料的名字。
    let harvest = FROM_HARVEST.iter().map(|row| {
        let picked = row.3.iter().find(|(_, i)| i.starts_with("harvest_"));
        (
            picked.map_or_else(String::new, |(_, i)| format!("_{i}")),
            row,
        )
    });
    let ground = FROM_GROUND.iter().map(|&rock| {
        let key: Map<String, Value> = [("R".to_owned(), json!(rock))].into_iter().collect();
        json!({"id": format!("{PROVISIONAL_PREFIX}outer_cobble_from_{rock}"),
            "station": "workbench", "shape": ["RR", "RR"], "key": key,
            "output": {"item": "cobble", "count": 4}})
    });
    let ground = ground.zip(FROM_GROUND).filter(|(_, rock)| exists(rock));
    base.chain(harvest)
        .filter(|(_, (out, _, _, keys))| exists(out) && keys.iter().all(|(_, i)| exists(i)))
        .map(|(tail, (out, count, shape, keys))| {
            let key: Map<String, Value> = keys
                .iter()
                .map(|(letter, item)| ((*letter).to_owned(), json!(item)))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}outer_{out}{tail}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": out, "count": count}})
        })
        .chain(ground.map(|(recipe, _)| recipe))
        .collect()
}
