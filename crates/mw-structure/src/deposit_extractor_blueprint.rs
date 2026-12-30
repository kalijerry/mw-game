//! 地壳萃取塔：底部的各口位可独立拆装，塔架沿竖直方向伸缩。

use mw_world::BlockRegistry;

/// 地壳萃取塔蓝图编号。
pub const ID: &str = "base:deposit_extractor";
/// 地壳萃取塔控制器。
pub const CONTROLLER: &str = "base:extractor_controller";

/// 方块表支持地壳萃取塔时提供蓝图。
pub fn blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
    for name in [
        CONTROLLER,
        "base:extractor_drill_head",
        "base:extractor_casing_t6",
        "base:port_item_out",
        "base:port_fluid_in_t7",
        "base:port_energy_t7",
    ] {
        blocks.lookup(name)?;
    }

    Some(
        r#"{
  "id": "base:deposit_extractor",
  "controllers": ["base:extractor_controller"],
  "cells": [
    {"at": [0,-1,0], "blocks": ["base:extractor_drill_head"]},
    {"at": [-1,0,0], "blocks": ["base:port_fluid_in_t7"], "port": "fluid_in"},
    {"at": [1,0,0], "blocks": ["base:port_item_out"], "port": "item_out"},
    {"at": [0,0,1], "blocks": ["base:port_energy_t7"], "port": "power"}
  ],
  "telescope": {
    "step": [0,1,0],
    "min": 3,
    "max": 7,
    "cells": [{"at": [0,1,0], "blocks": ["base:extractor_casing_t6"]}]
  }
}"#
        .to_owned(),
    )
}
