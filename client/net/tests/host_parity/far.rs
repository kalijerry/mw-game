//! 世界尽头和原点一样玩：同一串操作在原点和很远的地方各做一遍，看到的逐条相同（#2477）。

use crate::side::{self, Seen, Side};
use crate::{factory_scripts, scripts, window_scripts, world_scripts};
use mw_play::VoxelGame;
use mw_world::Coord;
use std::path::{Path, PathBuf};

/// 场地悬在半空，四周都是空气，各处的地形不影响结果。
const HEIGHT: Coord = 200;
/// 水平上限前一亿格。
const EDGE: Coord = 99_900_000_000;
/// 刚过 32 位整数能表示的范围。
const PAST_32_BITS: Coord = (1 << 31) + 4096;

type Script = fn(&mut Side) -> Seen;

fn world(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    let mut game = VoxelGame::open(Some(dir.clone()), side::SEED, crate::cfg()).unwrap();
    game.save().unwrap();
    dir
}

fn play(script: Script, x: Coord, z: Coord) -> Seen {
    let tmp = tempfile::tempdir().unwrap();
    let dir = world(tmp.path(), "world");
    script(&mut Side::hosted_at(dir, [x, HEIGHT, z]))
}

/// 原点和每个 `places` 看到的都一样。
fn same_at(places: &[(Coord, Coord)], script: Script) {
    let near = play(script, 0, 0);
    for &(x, z) in places {
        assert_eq!(play(script, x, z), near, "左是 ({x}, {z})，右是原点");
    }
}

macro_rules! at_the_edge {
    ($($module:ident::$name:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            same_at(&[(EDGE, -EDGE)], $module::$name);
        }
    )*};
}

at_the_edge!(
    scripts::placing_a_block_uses_one,
    scripts::a_door_is_placed_and_opened,
    scripts::a_bucket_scoops_and_pours,
    scripts::sand_falls_when_its_support_goes,
    scripts::tilling_and_sowing,
    window_scripts::a_chest_takes_and_gives_back,
    window_scripts::a_furnace_smelts_ore,
    world_scripts::poured_water_spreads,
    world_scripts::falling_into_a_pit_hurts,
    world_scripts::a_boat_is_put_on_water_and_taken_back,
    factory_scripts::a_hand_cranked_pipe_line_moves_items,
);

/// 走路、挖和捡东西，各种距离都查一遍。
#[test]
fn walking_digging_and_picking_up_at_every_distance() {
    let far = [1_000_000, PAST_32_BITS - 8192, PAST_32_BITS, EDGE];
    let places: Vec<_> = far.iter().flat_map(|&d| [(d, -d), (-d, d)]).collect();
    same_at(&places, scripts::digging_a_block_collects_it);
}
