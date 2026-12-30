//! 化工反应炉：三至七节炉膛，顶部线圈与催化床可逐格更换。

use mw_world::BlockRegistry;

/// 各档反应炉沿用的控制器方块。
pub const CONTROLLERS: [&str; 5] = [
    "base:chem_controller_t2",
    "base:chem_controller_t3",
    "base:chem_controller_t4",
    "base:chem_controller_t5",
    "base:chem_controller_t6",
];

/// 各档蓝图编号，与控制器一一对应。
pub const BLUEPRINTS: [&str; 5] = [
    "base:chem_reactor_t2",
    "base:chem_reactor_t3",
    "base:chem_reactor_t4",
    "base:chem_reactor_t5",
    "base:chem_reactor_t6",
];

/// 从低到高的三档加热线圈，位于控制器正上方。
pub const COILS: [&str; 3] = [
    "base:reaction_coil_t2",
    "base:reaction_coil_t4",
    "base:reaction_coil_t6",
];

/// 注册方块表能够识别的化工反应炉蓝图。
pub fn chem_reactor_blueprints(blocks: &dyn BlockRegistry) -> impl Iterator<Item = String> + '_ {
    BLUEPRINTS
        .into_iter()
        .zip(CONTROLLERS)
        .zip(2..=6)
        .filter_map(move |((id, controller), tier)| {
            let tiered = |key: &str| format!("base:{key}_t{tier}");
            let wall = tiered("shell");
            let power = tiered("port_energy");
            let fluid_in = tiered("port_fluid_in");
            let fluid_out = tiered("port_fluid_out");
            let required = [
                controller,
                &wall,
                &power,
                &fluid_in,
                &fluid_out,
                "base:catalyst_bed",
                "base:port_supply",
                "base:port_item_in",
                "base:port_item_out",
                COILS[0],
            ];
            if !required.iter().all(|k| blocks.lookup(k).is_some()) {
                return None;
            }
            let [low, middle, high] = COILS;
            Some(format!(
                r#"{{"id":"{id}","controllers":["{controller}"],"cells":[
                  {{"at":[0,1,0],"blocks":["{low}","?{middle}","?{high}"]}},
                  {{"at":[0,-1,0],"blocks":["base:catalyst_bed"]}},
                  {{"at":[-1,0,1],"blocks":["base:port_supply"],"port":"supply"}},
                  {{"at":[0,0,1],"blocks":["{power}"],"port":"power"}},
                  {{"at":[0,0,-1],"blocks":["base:port_item_in"],"port":"item_in"}},
                  {{"at":[1,0,-1],"blocks":["{fluid_in}"],"port":"fluid_in","index":0}},
                  {{"at":[2,0,-1],"blocks":["{fluid_in}"],"port":"fluid_in","index":1}},
                  {{"at":[1,0,1],"blocks":["{fluid_out}"],"port":"fluid_out","index":0}},
                  {{"at":[2,0,1],"blocks":["{fluid_out}"],"port":"fluid_out","index":1}}
                ],"telescope":{{"step":[1,0,0],"min":3,"max":7,
                  "cells":[{{"at":[1,0,0],"blocks":["{wall}"]}},
                           {{"at":[1,-1,0],"blocks":["{wall}"]}}],
                  "tail":[{{"at":[1,0,0],"blocks":["base:port_item_out"],"port":"item_out"}}]
                }}}}"#
            ))
        })
}
