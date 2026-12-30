//! 占好几格的整机：造型与占地一致，管线接任意一格。放下、倒下、视锥剔除、风机和车上机器见
//! `whole_machine_yard.rs`。
//! 蓝图复制与粘贴见 net-glue 的 `hosted/logistics/blueprint.rs`。
#![cfg(feature = "factory")]
mod rig_yard;

use mw_machine::machine_bodies::hulls;
use mw_scene::voxel::models::Models;
use mw_world::BlockPos;
use rig_yard::{client, models, Yard};
use std::collections::BTreeMap;

/// 大型发电设备的部件：只占自己那一格，画得高是为了在厂房里认得出来。
const DRAWN_TALL: [&str; 9] = [
    "base:turbine_hp_casing_t6",
    "base:turbine_lp_casing_t6",
    "base:turbine_generator_t6",
    "base:turbine_exciter_t6",
    "base:pool_rod_drive_t6",
    "base:pool_refueler_t6",
    "base:basin_cooling_pump_t6",
    "base:basin_hoist_t6",
    "base:cask_crane_t6",
];

/// 只占一格的零件：有立体造型，方块照普通单格登记，不进整机占格表。
const ONE_CELL_PARTS: [&str; 4] = [
    "base:acclimator_t3",
    "base:gear_large",
    "base:gear_shaft",
    "base:gear_small",
];

#[test]
fn every_rig_of_the_default_pack_fills_exactly_the_cells_its_machine_takes() {
    let models = models();
    let rigs: BTreeMap<&str, [i32; 3]> = models
        .rigs
        .blocks()
        .map(|(block, _, rig)| (block, rig.size.map(|n| n as i32)))
        .collect();
    let hulls: BTreeMap<String, [i32; 3]> = hulls()
        .iter()
        .map(|h| (format!("base:{}", h.block), h.size))
        .collect();
    let hulls: BTreeMap<&str, [i32; 3]> = hulls.iter().map(|(n, s)| (n.as_str(), *s)).collect();
    // 远行的部件不是机器：一格一件，靠摆放拼出整体。
    let (parts, machines): (BTreeMap<&str, [i32; 3]>, BTreeMap<_, _>) = rigs
        .into_iter()
        .partition(|(block, _)| block.starts_with("base:voyage_"));
    assert!(parts.values().all(|size| *size == [1, 1, 1]), "{parts:?}");
    for name in ONE_CELL_PARTS {
        assert_eq!(machines.get(name), Some(&[1, 1, 1]), "{name}");
    }
    let machines: BTreeMap<_, _> = machines
        .into_iter()
        .filter(|(block, _)| !ONE_CELL_PARTS.contains(block))
        .filter(|(block, _)| !DRAWN_TALL.contains(block))
        .collect();
    assert_eq!(machines, hulls);
}

#[test]
fn machines_left_without_a_picture_are_counted() {
    let full = client(&models());
    assert_eq!(full.undrawn_machines(), 0);
    // 旧资源文件夹里没有造型：占几格的都算缺，一格的照旧画方块、不算。
    let bare = client(&Models::default());
    // 接触网那样只画得高、只占主格的不算。
    let large = hulls().iter().filter(|h| !h.cells().is_empty()).count();
    assert!(large > 50);
    assert_eq!(bare.undrawn_machines(), large);
}

#[test]
fn a_pipe_into_any_cell_feeds_the_machine() {
    let at = BlockPos::new(8, 4, 8);
    let mut yard = Yard::new(at);
    yard.put(at, "press_t3");
    // 两头都是机器时货从坐标小的一头流向大的一头。
    let source = at.offset([-4, 0, 1]);
    yard.put(source, "crusher");
    yard.put(at.offset([-3, 0, 1]), "pipe_t0");
    yard.put(at.offset([-2, 0, 1]), "pipe_t0");
    let ind = &mut yard.state.industry;
    let ingot = ind.items().id("iron_ingot").unwrap().0;
    ind.with_machine(source, |m| m.output.insert(ingot, 4));
    let mut got = 0;
    for _ in 0..200 {
        yard.advance(50);
        let ind = &mut yard.state.industry;
        got = ind.with_machine(at, |it| it.input.count(ingot)).unwrap();
        if got == 4 {
            break;
        }
    }
    assert_eq!(got, 4, "货从后排那一格进主格的机器");
}
