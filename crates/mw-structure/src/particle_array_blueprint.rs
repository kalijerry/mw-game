//! 微粒收集阵列蓝图：每段一个收集单元，末端用物品出口封接。

use mw_world::BlockRegistry;

/// 微粒收集阵列的蓝图编号。
pub const PARTICLE_ARRAY_ID: &str = "base:particle_array";
/// 微粒收集阵列控制器的方块名。
pub const PARTICLE_ARRAY_CTRL: &str = "base:particle_array_controller";

const MIN_CELLS: u32 = 4;
/// 微粒阵列可容纳的最大收集单元数。
pub const MAX_PARTICLE_ARRAY_CELLS: u8 = 32;
const SHELL: &str = "base:particle_array_shell";
const CELL: &str = "base:particle_array_cell";
const OUTPUT: &str = "base:particle_array_output";
const POWER: &str = "base:particle_array_energy_port";
const FLUID_IN: &str = "base:port_fluid_in_t6";
const FLUID_OUT: &str = "base:port_fluid_out_t6";

/// 生成阵列蓝图。朝北时单元从控制器沿 +x 排开，外壳托在控制器和单元下方。
/// 方块表缺少任一组件时不登记，精简宿主仍可运行。
pub fn particle_array_blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
    let required = [
        PARTICLE_ARRAY_CTRL,
        SHELL,
        CELL,
        OUTPUT,
        POWER,
        FLUID_IN,
        FLUID_OUT,
    ];
    required
        .into_iter()
        .all(|name| blocks.lookup(name).is_some())
        .then(|| {
            format!(
                r#"{{
  "id": "{PARTICLE_ARRAY_ID}",
  "controllers": ["{PARTICLE_ARRAY_CTRL}"],
  "cells": [
    {{"at":[0,-1,0],"blocks":["{SHELL}"]}},
    {{"at":[-1,0,0],"blocks":["{POWER}"],"port":"power"}},
    {{"at":[0,0,-1],"blocks":["{FLUID_IN}"],"port":"fluid_in"}},
    {{"at":[0,0,1],"blocks":["{FLUID_OUT}"],"port":"fluid_out"}}
  ],
  "telescope": {{
    "step":[1,0,0],
    "min":{MIN_CELLS},
    "max":{MAX_PARTICLE_ARRAY_CELLS},
    "cells":[
      {{"at":[1,0,0],"blocks":["{CELL}"]}},
      {{"at":[1,-1,0],"blocks":["{SHELL}"]}}
    ],
    "tail":[{{"at":[1,0,0],"blocks":["{OUTPUT}"],"port":"item_out"}}]
  }}
}}"#
            )
        })
}
