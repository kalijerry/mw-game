//! 蓝图：四格储液芯、隔板、罐壁和各格独立的流体口。

use mw_world::BlockRegistry;

/// 通用工艺宿主识别的分格储罐蓝图。
pub const COMPARTMENT_TANK_ID: &str = "base:blueprint_compartment_tank";
/// 四格分格储罐的控制器。
pub const COMPARTMENT_TANK_CTRL: &str = "base:compartment_tank_controller_t1";
/// 一级罐的储液格数。
pub const COMPARTMENT_CELLS: u8 = 4;

const CELL: &str = "base:tank_cell_t1";
const SHELL: &str = "base:shell_t1";
const FLUID_IN: &str = "base:port_fluid_in_t1";
const AUTO_IN: &str = "base:port_fluid_multi_t1";
const FLUID_OUT: &str = "base:port_fluid_out_t1";

/// 生成分格储罐蓝图。各格有可选的独立进、出液口，控制器后还可装一个自动进液口。
pub fn compartment_tank_blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
    let required = [COMPARTMENT_TANK_CTRL, CELL, SHELL, FLUID_IN, FLUID_OUT];
    if required.iter().any(|name| blocks.lookup(name).is_none()) {
        return None;
    }
    let layers = COMPARTMENT_CELLS;
    let mut ports = Vec::new();
    if blocks.lookup(AUTO_IN).is_some() {
        ports.push(format!(
            r#"{{"at":[-1,0,0],"blocks":["{AUTO_IN}"],"port":"fluid_in","index":{layers},"optional":true}}"#
        ));
    }
    for i in 0..layers {
        let x = 2 * i + 1;
        ports.push(format!(
            r#"{{"at":[{x},0,-1],"blocks":["{FLUID_IN}"],"port":"fluid_in","index":{i},"optional":true}}"#
        ));
        ports.push(format!(
            r#"{{"at":[{x},0,1],"blocks":["{FLUID_OUT}"],"port":"fluid_out","index":{i},"optional":true}}"#
        ));
    }
    let ports = ports.join(",");
    Some(format!(
        r#"{{"id":"{COMPARTMENT_TANK_ID}","controllers":["{COMPARTMENT_TANK_CTRL}"],"cells":[{ports}],
            "telescope":{{"step":[2,0,0],"min":{layers},"max":{layers},"cells":[
                {{"at":[1,0,0],"blocks":["{CELL}"]}},
                {{"at":[2,0,0],"blocks":["{SHELL}"]}},
                {{"at":[1,-1,0],"blocks":["{SHELL}"]}},
                {{"at":[1,1,0],"blocks":["{SHELL}","?base:plant_glass"]}}
            ],"tail":[{{"at":[1,0,0],"blocks":["{SHELL}"]}}]}}}}"#
    ))
}
