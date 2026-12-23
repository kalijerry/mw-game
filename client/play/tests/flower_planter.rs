//! 区域种植装置（单机）：通电后把耕地种上真作物，作物照常归农田生长。
#![cfg(all(feature = "factory", feature = "farm"))]

use mw_items::ItemStack;
use mw_play::{SiteValue, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry};

fn frames(game: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        game.frame(&Default::default(), 0.1);
    }
}

fn row(game: &mut VoxelGame, p: BlockPos, key: &str) -> Option<String> {
    let page = game.site_page_at(p).expect("应有页面");
    page.rows
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| match v {
            SiteValue::Key(k) => k.to_string(),
            SiteValue::Text(t) | SiteValue::Item(t) | SiteValue::Fluid(t) => t.clone(),
        })
}

fn place(game: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = game.registry().lookup(name).expect(name);
    game.set_block(at, id);
}

fn name(game: &mut VoxelGame, at: BlockPos) -> String {
    let id = game.block(at).expect("已加载");
    game.registry().def(id).expect("方块").name.clone()
}

fn fill(game: &mut VoxelGame, at: BlockPos, item: &str) {
    let (items, _) = mw_play::default_items().unwrap();
    let id = items.id(item).unwrap();
    game.chest_at(at)
        .expect("箱子")
        .write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(id, 64)));
}

#[test]
fn powered_planter_sows_empty_farmland() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 946, cfg).unwrap();
    let f = mw_player::cell_at(game.player().body.pos);
    let p = BlockPos::new(f.x, f.y + 3, f.z);
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.05);
        if game.block(p).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let near =
        |x: i32, y: i32, z: i32| BlockPos::new(p.x + coord(x), p.y + coord(y), p.z + coord(z));
    for x in -4..=4 {
        for z in -4..=4 {
            place(&mut game, near(x, 0, z), "base:air");
            place(&mut game, near(x, -1, z), "base:stone");
        }
    }
    let soil = [(-2, 0), (-3, 1), (2, 2), (4, -4)];
    for (x, z) in soil {
        place(&mut game, near(x, -1, z), "base:farmland");
    }
    place(&mut game, p, "base:area_planter");
    place(&mut game, near(1, 0, 0), "base:chest");
    place(&mut game, near(0, 0, -1), "base:cable");
    place(&mut game, near(0, 0, -2), "base:chaff_burner");
    place(&mut game, near(1, 0, -2), "base:chest");
    frames(&mut game, 5);
    fill(&mut game, near(1, 0, 0), "seed_wheat");
    fill(&mut game, near(1, 0, -2), "straw");
    frames(&mut game, 100);
    for (x, z) in soil {
        assert_eq!(name(&mut game, near(x, 0, z)), "base:crop_wheat_s1");
    }
    assert_eq!(name(&mut game, near(3, 0, 3)), "base:air");
    assert_eq!(row(&mut game, p, "planter_sown").as_deref(), Some("4"));
    // 农田认领了这株：准星能看到养分和作物名。
    let crop = near(-2, 0, 0);
    let hit = mw_player::Hit {
        cell: mw_player::CellVec::new(crop.x, crop.y, crop.z),
        normal: mw_player::CellVec::Y,
        distance: 2.0,
    };
    let lines = game.look_info(Some(hit), true).unwrap().lines;
    assert!(lines.iter().any(|l| l.contains("养分")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("小麦")), "{lines:?}");

    // 挖掉一株会补种。
    place(&mut game, near(2, 0, 2), "base:air");
    frames(&mut game, 80);
    assert_eq!(name(&mut game, near(2, 0, 2)), "base:crop_wheat_s1");
}
