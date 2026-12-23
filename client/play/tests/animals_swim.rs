//! 牲畜掉进水里会浮着游回岸，不会站在水面上。

#![cfg(feature = "husbandry")]

use mw_play::{husbandry_pack, PackConfig, VoxelGame, ANIMAL_DAIRY_KIND};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry, Coord};
use std::time::Duration;

#[test]
fn a_cow_over_water_sinks_in_and_swims_ashore() {
    let stream = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let packs = PackConfig::with_packs(vec![husbandry_pack()]);
    let mut game = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        202,
        stream,
        Default::default(),
        packs,
    )
    .unwrap();
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(Duration::from_millis(2));
    }
    let feet = game.player().body.pos;
    let at = |dx: i32, dy: i32, dz: i32| {
        BlockPos::new(
            feet.x.floor() as Coord + coord(dx),
            feet.y.round() as Coord + coord(dy),
            feet.z.floor() as Coord + coord(dz),
        )
    };
    // 石台中间挖一个三格深的水池，水面与岸齐平。
    let stone = game.registry().lookup("base:stone").unwrap();
    let water = game.registry().lookup("base:water").unwrap();
    for (dx, dz) in (-9..=9).flat_map(|x| (-9..=9).map(move |z| (x, z))) {
        let pool = i32::abs(dx - 5) <= 2 && i32::abs(dz) <= 2;
        game.set_block(at(dx, -4, dz), stone);
        for dy in -3..0 {
            game.set_block(at(dx, dy, dz), if pool { water } else { stone });
        }
        for dy in 0..4 {
            game.set_block(at(dx, dy, dz), mw_world::AIR);
        }
    }
    let spot = at(5, 2, 0);
    let mm = [spot.x * 1_000 + 500, spot.y * 1_000, spot.z * 1_000 + 500];
    let id = game.spawn_actor_kind(ANIMAL_DAIRY_KIND, mm, None).unwrap();

    let bank = at(0, 0, 0).y * 1_000;
    let mut lowest = Coord::MAX;
    for _ in 0..400 {
        game.frame(&FrameInput::default(), 0.05);
        lowest = lowest.min(game.actor_record(id).unwrap().pose.pos_mm[1]);
    }
    let end = game.actor_record(id).unwrap().pose.pos_mm;
    assert!(
        lowest < bank - 400,
        "没有沉进水里：最低 {lowest}，岸面 {bank}"
    );
    let dx = end[0].div_euclid(1_000) - at(5, 0, 0).x;
    let dz = end[2].div_euclid(1_000) - at(0, 0, 0).z;
    assert!(
        end[1] == bank && (dx.abs() > 2 || dz.abs() > 2),
        "没有上岸：{end:?}，岸面 {bank}"
    );
}
