//! 谐导棒场景进场后：组装机通着电，放青铜板和控制板能装出端帽。

use mw_play::{Mode, Survival, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn the_assembler_makes_a_wand_cap() {
    let dir = std::env::temp_dir().join(format!("mw-trial-wand-cap-{}", std::process::id()));
    mw_trials::build("wand", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let at = BlockPos::new(2, mw_world::coord(FLAT_SURFACE as i32 + 1), -4);
    mw_showcase::ctx::goto(&mut game, at).unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = mw_items::PlayerInv::new();
    inv.sync(&items);
    for (slot, name, n) in [(0, "plate_bronze", 2), (1, "control_board_t1", 1)] {
        let item = items.id(name).unwrap();
        inv.inv.set(slot, Some(mw_items::ItemStack::new(item, n)));
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, at, "plate_bronze", 2).unwrap();
    game.put_input(&mut s, at, "control_board_t1", 1).unwrap();
    mw_showcase::ctx::advance_ms(&mut game, 30_000);
    eprintln!("{:?}", game.site_page_at(at).map(|p| p.rows));
    let i = game.industry().unwrap();
    eprintln!("{:?} machine={}", i.machine_recipe(at), i.is_machine(at));
    game.take_output(&mut s, at, "wand_cap_t1", 1)
        .expect("端帽出料");
    std::fs::remove_dir_all(&dir).unwrap();
}
