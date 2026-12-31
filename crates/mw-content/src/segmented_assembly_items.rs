//! 分段装配线产品及其顺序配料。每一项输入占一段，每段加工四秒。

use crate::whole_machines::{Entry, Good, Topic};
use mw_items::{Catalog, DataError};

// 这个主题没有整件设备；资源包脚本按这张表读取设备键。
const PARTS: [Entry; 0] = [];

pub(crate) const TOPIC: Topic = Topic {
    machines: &PARTS,
    goods: &[DRIVE],
    uses: &[(
        "assembly_servo_drive_motor",
        ("motor_unit", 2),
        &[("assembly_servo_drive", 1), ("motor_constant", 1), ("cable_t3", 1)],
    )],
};

const DRIVE: Good = ("assembly_servo_drive", "装配伺服驱动件", 0x6689a4);
const INPUTS: &[(&str, u32)] = &[
    ("iron_plate", 2),
    ("wire", 2),
    ("gear_iron", 1),
    ("insulation_layer", 1),
    ("circuit", 1),
    ("gear_steel", 1),
    ("wire_silver", 1),
];

pub(crate) fn append_recipes(catalog: &mut Catalog) -> Result<(), DataError> {
    use serde_json::json;

    let recipes: Vec<_> = (3..=7)
        .map(|segments| {
            let inputs: Vec<_> = INPUTS[..segments]
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({
                "id": format!("segmented_assembly_drive_{segments}"),
                "station": "segmented_assembly",
                "inputs": inputs,
                "output": {"item": DRIVE.0, "count": segments - 2},
                "time_ms": mw_machine::segmented_assembly::ASSEMBLY_STAGE_MS * segments as u64,
                "energy": 80 * segments
            })
        })
        .collect();
    catalog.append(r#"{"items":[]}"#, &json!({"recipes": recipes}).to_string())
}
