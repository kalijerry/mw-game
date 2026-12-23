//! 蜂箱看得见周围：旁边的堆肥箱记进场地，气候取所在地区。

#![cfg(all(feature = "husbandry", feature = "factory"))]

mod kit;
use kit::cfg_near as cfg;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

fn frames(game: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        game.frame(&Default::default(), 0.05);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_placed_apiary_reads_its_surroundings() {
    let mut game = VoxelGame::open(None, 943, cfg()).unwrap();
    let f = mw_player::cell_at(game.player().body.pos);
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    for _ in 0..3000 {
        frames(&mut game, 1);
        if game.block(p).is_some() && game.stream_is_idle() {
            break;
        }
    }
    let composter = game.registry().lookup("base:composter").unwrap();
    game.set_block(BlockPos::new(p.x, p.y, p.z + 3), composter);
    let wood = game.registry().lookup("base:apiary_wood").unwrap();
    game.set_block(p, wood);
    frames(&mut game, 100);
    let view = game.apiary_view(p).expect("应有蜂箱");
    assert_eq!(view.near, ["base:composter".to_owned()]);
    let (temp, humid) = mw_worldgen::water_tone::climate_band_at(943, p.x.into(), p.z.into());
    assert_eq!(view.climate, (temp, humid));
}
