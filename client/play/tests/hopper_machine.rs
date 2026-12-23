#![cfg(feature = "factory")]
//! 漏斗供料的产线要算“动起来了”。出料与缺动力的用例在
//! `client/glue/tests/hosted/factory/hopper_machine.rs`；这一项本地服务还做不到，先留在旧单机。

use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry};

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

fn step_ms(g: &mut VoxelGame, mut left: u64, frame: u64) {
    while left > 0 {
        let step = left.min(frame);
        g.frame(&FrameInput::default(), step as f32 / 1000.0);
        left -= step;
    }
}

fn build(g: &mut VoxelGame) {
    let p = mw_player::cell_at(g.player().body.pos);
    let at = |dy: i32| BlockPos::new(p.x + 2, p.y + coord(dy), p.z);
    let parts = [
        (at(3), "base:chest"),
        (at(4), "base:hopper_floor"),
        (at(5), "base:crusher"),
        (at(6), "base:hopper_floor"),
        (at(7), "base:chest"),
    ];
    let hub = BlockPos::new(p.x + 3, p.y + 5, p.z);
    for (pos, name) in parts.into_iter().chain([(hub, "base:wind_hub")]) {
        let id = g.registry().lookup(name).unwrap();
        g.set_block(pos, id).unwrap();
    }
    step_ms(g, 16, 16);
    let ore = g.items().id("iron_ore").unwrap();
    let chest = g.chest_at(at(7)).unwrap();
    let mut chest = chest.write().unwrap();
    chest.set_slot(0, Some(ItemStack::new(ore, 8)));
}

#[test]
fn a_hopper_fed_line_counts_as_running_until_the_ore_is_used_up() {
    for frame in [16, 100] {
        let mut g = game();
        build(&mut g);
        assert!(!g.line_running(), "还没出货");
        step_ms(&mut g, 20_000, frame);
        assert!(g.line_running(), "漏斗在接成品，算产线动起来了");
        step_ms(&mut g, 112_000, frame);
        assert!(!g.line_running(), "料用完就停了");
    }
}
