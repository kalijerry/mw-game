//! 数据中心：按小机房图纸搭好，接电、灌水、备料，交换机柜旁贴着一块库网控制核。

use crate::hosted::{at, settle};
use anyhow::{Context, Result};
use mw_network::authority::Scene;
use mw_play::HALL_PRINTS;
use mw_world::Coord;

/// 终端在世界里的位置；机房从这里往东、往南铺。
const TERMINAL: (i32, i32) = (-11, -22);
/// 进料口里备的料：总装台的五条支路，够装十六台服务器。
const STOCK: [(&str, u32); 5] = [
    ("server_mainboard", 16),
    ("memory_stick", 64),
    ("psu_module", 32),
    ("cold_plate", 32),
    ("plate_steel", 32),
];

pub(crate) fn datacenter(scene: &mut Scene<'_>) -> Result<()> {
    let print = HALL_PRINTS.iter().find(|p| p.id == "data_shop");
    let print = print.context("缺数据机房图纸")?;
    let terminal = at(TERMINAL.0, 1, TERMINAL.1);
    // 图纸上的格子换到世界里。
    let cell = |c: [i32; 3]| -> [Coord; 3] {
        std::array::from_fn(|i| terminal[i] + Coord::from(c[i] - print.terminal[i]))
    };
    scene.load(cell([0, 0, 0]), cell(print.last))?;
    for (from, block) in print.layout() {
        scene.put(cell(from), block)?;
    }
    scene.put(terminal, print.terminal_block)?;
    for z in [4, 8] {
        scene.put(cell([25, 1, z]), "cable_t6")?;
        scene.put(cell([26, 1, z]), "creative_source")?;
        // 整间机房的用电超过两台创造电源，每口再贴一台。
        scene.put(cell([25, 2, z]), "creative_source")?;
    }
    scene.put(cell([21, 1, 8]), "vault_hub_core")?;
    settle(scene, 40)?;
    for (item, n) in STOCK {
        scene.feed(cell([0, 1, 4]), item, n)?;
    }
    scene.pour(cell([0, 1, 12]), "distilled_water", 8_000)
}
