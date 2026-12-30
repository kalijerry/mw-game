//! 分段装配线蓝图。北向基准下沿东侧延伸，进料口在对应段壳体上方。

use mw_world::BlockRegistry;

/// 各档成形蓝图与既有控制器的对应关系。
pub const ASSEMBLY_TIERS: [(&str, &str, u8); 5] = [
    (
        "base:segmented_assembly_t3",
        "base:assembly_line_controller_t3",
        3,
    ),
    (
        "base:segmented_assembly_t4",
        "base:assembly_line_controller_t4",
        4,
    ),
    (
        "base:segmented_assembly_t5",
        "base:assembly_line_controller_t5",
        5,
    ),
    (
        "base:segmented_assembly_t6",
        "base:assembly_line_controller_t6",
        6,
    ),
    (
        "base:segmented_assembly_t7",
        "base:assembly_line_controller_t7",
        7,
    ),
];

/// 按方块表装载三至七段蓝图。末端出料口随段数向外移动。
pub fn segmented_assembly_blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
    ASSEMBLY_TIERS
        .iter()
        .filter_map(|&(id, controller, tier)| {
            let energy = format!("base:port_energy_t{tier}");
            let complete = [
                controller,
                energy.as_str(),
                "base:shell_t3",
                "base:port_item_in",
                "base:port_item_out",
            ]
            .into_iter()
            .all(|key| blocks.lookup(key).is_some());
            complete.then(|| {
                format!(
                    r#"{{"id":"{id}","controllers":["{controller}"],"cells":[
{{"at":[0,0,1],"blocks":["{energy}"],"port":"power"}}
],"telescope":{{"step":[1,0,0],"min":3,"max":7,"cells":[
{{"at":[1,0,0],"blocks":["base:shell_t3"]}},
{{"at":[1,1,0],"blocks":["base:port_item_in"],"port":"item_in"}}
],"tail":[{{"at":[1,0,0],"blocks":["base:port_item_out"],"port":"item_out"}}]}}}}"#
                )
            })
        })
        .collect()
}
