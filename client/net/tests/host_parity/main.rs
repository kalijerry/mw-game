//! 同一串玩家操作分别在旧单机和进程内服务上跑，比较看到的方块和背包（#3049）。
//!
//! 加一项玩法就在 `scripts.rs` 里加一段脚本和一个同名测试。脚本只能用 [`Side`] 的公开动作，
//! 这样两边收到的输入一样。两种宿主本来就故意不同的地方，写在脚本旁边。
mod factory_scripts;
mod far;
mod faraway;
mod life_scripts;
mod life_side;
mod observe;
mod scripts;
mod side;
mod window_scripts;
mod windows;
mod world_scripts;

use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use side::{Seen, Side};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    }
}

/// 两边各跑一遍，观察记录逐条相同。
fn same(script: fn(&mut Side) -> Seen) {
    let tmp = tempfile::tempdir().unwrap();
    // 和桌面端“新建世界”同一个次序：旧单机的流程建好，进程内服务接着开。
    let world = |name: &str| {
        let dir = tmp.path().join(name);
        let mut game = VoxelGame::open(Some(dir.clone()), side::SEED, cfg()).unwrap();
        game.save().unwrap();
        dir
    };
    let single = script(&mut Side::single(world("single")));
    let hosted = script(&mut Side::hosted(world("hosted")));
    assert_eq!(hosted, single, "左是进程内服务，右是旧单机");
}

macro_rules! parity {
    ($($name:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            same(scripts::$name);
        }
    )*};
}

parity!(
    digging_a_block_collects_it,
    placing_a_block_uses_one,
    two_slabs_make_a_block,
    a_door_is_placed_and_opened,
    a_bucket_scoops_and_pours,
    a_torch_goes_on_the_floor,
    stairs_face_the_player,
    a_drawer_uses_a_depth_kit,
    a_bed_takes_two_cells,
    mining_stone_with_a_pickaxe,
    a_broken_door_comes_back,
    sand_falls_when_its_support_goes,
    tilling_and_sowing,
    a_campfire_takes_ore,
);

macro_rules! window_parity {
    ($($name:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            same(window_scripts::$name);
        }
    )*};
}

window_parity!(
    items_move_around_the_bag,
    a_chest_takes_and_gives_back,
    planks_and_a_bench_are_crafted,
    a_furnace_smelts_ore,
    shift_clicking_into_a_furnace,
    a_chest_set_by_command_opens,
);

macro_rules! world_parity {
    ($($name:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            same(world_scripts::$name);
        }
    )*};
}

world_parity!(
    poured_water_spreads,
    falling_into_a_pit_hurts,
    water_catches_a_fall,
    a_wrench_turns_stairs,
    a_boat_is_put_on_water_and_taken_back,
);

#[test]
fn a_hand_cranked_pipe_line_moves_items() {
    same(factory_scripts::a_hand_cranked_pipe_line_moves_items);
}

macro_rules! life_parity {
    ($($name:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            same(life_scripts::$name);
        }
    )*};
}

life_parity!(
    dying_drops_the_bag_and_respawns_at_spawn,
    a_bed_binds_the_respawn_point,
    going_to_the_far_field_and_back,
);
