//! 占好几格的整机：造型与占地一致，管线接任意一格。放下、倒下、视锥剔除、风机和车上机器见
//! `whole_machine_yard.rs`。
//! 蓝图一条还留在旧单机宿主上：旧单机粘贴时，整机的占位格被占会当场报“挡住一处”；
//! 联机排活只看主格，报告成排上一格、跳过零格。
#![cfg(feature = "factory")]
#[allow(dead_code)]
mod common;
mod rig_yard;

use common::cfg;
use mw_machine::machine_bodies::hulls;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_world::{BlockPos, BlockRegistry, AIR};
use rig_yard::{client, models, Yard};
use std::collections::BTreeMap;
use std::time::Duration;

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

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 一局，和玩家头顶上方一块空地。
fn game() -> (VoxelGame, BlockPos) {
    let mut g = VoxelGame::open_with(&models(), None, 7, cfg()).unwrap();
    for _ in 0..600 {
        run(&mut g, 10);
        let p = mw_player::cell_at(g.player().body.pos);
        let at = BlockPos::new(p.x, p.y + 6, p.z);
        let ready = |d: [i32; 3]| g.block(at.offset(d)) == Some(AIR);
        if g.player().body.on_ground && ready([4, 4, 4]) && ready([-4, 0, -4]) {
            return (g, at);
        }
    }
    panic!("世界没有载入");
}

fn put(g: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = g.registry().lookup(name).unwrap();
    assert!(g.set_block(at, id).is_some(), "{name} 没放上");
}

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
    let machines: BTreeMap<_, _> = machines
        .into_iter()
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
    let large = hulls().iter().filter(|h| h.size != [1, 1, 1]).count();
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

#[test]
fn a_blueprint_copies_a_whole_machine_once_and_needs_room_for_all_of_it() {
    let (mut g, at) = game();
    put(&mut g, at, "base:press_t3:east");
    run(&mut g, 4);
    let bp = g
        .blueprint_copy(at.offset([-3, 0, -3]), at.offset([3, 3, 3]))
        .unwrap();
    assert_eq!(bp.cells.iter().filter(|c| **c > 0).count(), 1, "只记主格");
    let origin = at.offset([-3, 5, -3]);
    let home = at.offset([0, 5, 0]);
    let taken = home.offset([0, 2, 1]);
    put(&mut g, taken, "base:stone");
    let report = g.blueprint_paste(&bp, origin, None);
    assert_eq!((report.placed, report.blocked), (0, 1), "有一格被占就不放");
    g.set_block(taken, AIR);
    assert_eq!(g.blueprint_paste(&bp, origin, None).placed, 1);
    run(&mut g, 4);
    assert_eq!(g.machine_home(taken), home, "补齐后朝向和原来一样");
}
