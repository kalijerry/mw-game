//! 量子线的物品和纯固体工序（数量全部暂定，待平衡）。
//!
//! 原片洗成超纯衬底，溅射一层铝膜，再斜着镀两次夹一层氧化膜做成微结，划片，最后在液氮和氦里冷筛配对。
//! 配不上对的芯片不扔：做专用求解柜的芯片、量子传感器和复用控制线。规则在 `mw-quantum`，
//! 带流体的工序在 `data/topics/quantum.json`。

use serde_json::{json, Value};

use super::balance::{PROVISIONAL_PREFIX, STEP_MS};

/// 本专题新增的物品：键、中文名、颜色。
const ITEMS: [(&str, &str, u32); 13] = [
    ("quantum_substrate", "超纯衬底", 0x70_78_90),
    ("film_wafer", "超导薄膜片", 0x9C_A8_C0),
    ("junction_wafer", "微结片", 0x88_78_C8),
    ("qubit_die", "待筛量子芯片", 0x70_60_A8),
    ("qubit_pair", "配对量子芯片", 0x60_B0_F0),
    ("qubit_odd", "落单量子芯片", 0x80_90_A8),
    ("quantum_sensor", "量子传感器", 0x50_D0_B0),
    ("helium3_charge", "氦三充装瓶", 0x90_E0_F8),
    ("control_harness", "低温控制线束", 0xD0_A0_60),
    ("control_harness_mux", "复用控制线束", 0xE8_C0_70),
    ("problem_tape", "题带", 0x48_50_58),
    ("ratio_card", "配比卡", 0xF0_D8_80),
    ("chip_carrier", "芯片载板", 0xC8_B0_78),
];

/// 一条装配机工序。
struct Step {
    id: &'static str,
    made: (&'static str, u32),
    needs: &'static [(&'static str, u32)],
    ms: u64,
}

const STEPS: [Step; 5] = [
    Step {
        id: "chip_carrier",
        made: ("chip_carrier", 2),
        needs: &[("ceramic_substrate", 1), ("wire_gold", 2)],
        ms: 4000,
    },
    Step {
        id: "control_harness",
        made: ("control_harness", 1),
        needs: &[
            ("wire_gold", 4),
            ("tube_aluminum", 2),
            ("polyimide_film", 1),
        ],
        ms: 8000,
    },
    // 一束顶两束，热量几乎不变；落单芯片在低温端做开关。
    Step {
        id: "control_harness_mux",
        made: ("control_harness_mux", 1),
        needs: &[
            ("control_harness", 1),
            ("qubit_odd", 1),
            ("control_board_t6", 1),
        ],
        ms: 12000,
    },
    Step {
        id: "quantum_sensor",
        made: ("quantum_sensor", 1),
        needs: &[("qubit_odd", 1), ("chip_carrier", 1)],
        ms: 8000,
    },
    Step {
        id: "problem_tape",
        made: ("problem_tape", 4),
        needs: &[("film_polyethylene", 2), ("powder_nickel", 1)],
        ms: 4000,
    },
];

/// 物品行，接在分片物品之后。
pub(super) fn item_rows() -> Vec<Value> {
    let row = |(key, name, color)| {
        json!({"key": key, "name": name, "category": "material",
               "max_stack": super::DEFAULT_STACK, "color": color})
    };
    ITEMS.map(row).into()
}

/// 固体工序的配方行；缺任何一种料或成品的那条不给。
pub(super) fn quantum_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let known = |s: &&Step| exists(s.made.0) && s.needs.iter().all(|n| exists(n.0));
    let row = |s: &Step| {
        let needs = s.needs.iter();
        let needs: Vec<_> = needs.map(|(k, n)| json!({"item": k, "count": n})).collect();
        // 装配机没有平衡表行，按工时计能耗（与组件配方一致）。
        json!({"id": format!("{PROVISIONAL_PREFIX}{}", s.id), "station": "assembler",
               "output": {"item": s.made.0, "count": s.made.1}, "inputs": needs,
               "time_ms": s.ms, "energy": s.ms / STEP_MS})
    };
    STEPS.iter().filter(known).map(row).collect()
}
