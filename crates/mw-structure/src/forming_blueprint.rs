//! 多模成型车间蓝图：同档机架沿 +x 伸缩，物品出口随尾节移动。

use mw_world::BlockRegistry;

/// 机架节数范围。
pub const MIN_SEGMENTS: u32 = 3;
/// 最长机架节数。
pub const MAX_SEGMENTS: u32 = 7;

/// 每档的独立蓝图编号、控制器、通用机架及能量口。
pub const FORMING_TIERS: [(&str, &str, &str, &str); 5] = [
    (
        "base:forming_t2",
        "base:forming_controller_t2",
        "base:shell_t2",
        "base:port_energy_t2",
    ),
    (
        "base:forming_t3",
        "base:forming_controller_t3",
        "base:shell_t3",
        "base:port_energy_t3",
    ),
    (
        "base:forming_t4",
        "base:forming_controller_t4",
        "base:shell_t4",
        "base:port_energy_t4",
    ),
    (
        "base:forming_t5",
        "base:forming_controller_t5",
        "base:shell_t5",
        "base:port_energy_t5",
    ),
    (
        "base:forming_t6",
        "base:forming_controller_t6",
        "base:shell_t6",
        "base:port_energy_t6",
    ),
];

/// 是否是任一档成型车间控制器。
pub fn is_forming_controller(name: &str) -> bool {
    FORMING_TIERS.iter().any(|&(_, block, _, _)| name == block)
}

/// 装入方块表里部件齐全的各档成型蓝图。
pub fn blueprints(blocks: &dyn BlockRegistry) -> impl Iterator<Item = String> + '_ {
    FORMING_TIERS
        .into_iter()
        .filter_map(move |(id, ctrl, frame, power)| {
            let names = [
                ctrl,
                frame,
                power,
                "base:port_item_in",
                "base:port_item_out",
                "base:port_supply",
            ];
            if names.iter().any(|name| blocks.lookup(name).is_none()) {
                return None;
            }
            Some(format!(
                r#"{{"id":"{id}","controllers":["{ctrl}"],"cells":[
{{"at":[0,0,-1],"blocks":["base:port_item_in"],"port":"item_in"}},
{{"at":[0,0,1],"blocks":["{power}"],"port":"power"}},
{{"at":[0,1,0],"blocks":["base:port_supply"],"port":"supply"}}
],"telescope":{{"step":[1,0,0],"min":{MIN_SEGMENTS},"max":{MAX_SEGMENTS},
"cells":[{{"at":[1,0,0],"blocks":["{frame}"]}}],
"tail":[{{"at":[1,0,0],"blocks":["base:port_item_out"],"port":"item_out"}}]}}}}"#
            ))
        })
}
