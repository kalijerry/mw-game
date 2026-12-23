//! 占好几格的整机只放主格也会补齐，缺一角就整台倒下。其余整机用例在 `whole_machine_yard.rs`；
//! 这一项还依赖旧单机。
#![cfg(feature = "factory")]
#[allow(dead_code)]
mod common;

use common::cfg;
use mw_play::{conduit_group, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::Duration;

fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = read("blocks.json");
    let mut models = Models::from_pack(&templates, &blocks, &conduit_group).unwrap();
    let rigs = mw_scene::voxel::rig::book::topics(dir.as_ref()).unwrap();
    models.add_rigs(&blocks, &rigs).unwrap();
    models
}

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
fn a_lone_home_cell_grows_into_the_whole_machine_and_falls_as_one() {
    let (mut g, at) = game();
    put(&mut g, at, "base:press_t3");
    run(&mut g, 4);
    // 三格宽、四格高、两格深，去掉左上角空着的两格。
    let corner = at.offset([1, 3, 1]);
    assert_eq!(g.machine_home(corner), at);
    assert_eq!(g.block(at.offset([-1, 3, 0])), Some(AIR), "空着的格子不占");
    let outline = g.outline_groups([corner.x, corner.y, corner.z]);
    assert_eq!(outline.concat().len(), 22);
    assert!(g.industry().unwrap().is_machine(at));
    assert_eq!(g.rig_stands().len(), 1);

    g.set_block(corner, AIR);
    run(&mut g, 4);
    for off in [[0, 0, 0], [-1, 0, 0], [1, 2, 1]] {
        assert_eq!(g.block(at.offset(off)), Some(AIR), "{off:?} 应随整台倒下");
    }
    assert!(!g.industry().unwrap().is_machine(at));
    assert!(g.rig_stands().is_empty());
}
