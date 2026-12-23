//! 光束传能（单机）：发生器经两座中继给析谐炉供电，挡住光路就断，挪开恢复。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, SiteValue, Survival, VoxelGame};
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

#[test]
fn power_crosses_a_gap_on_a_clear_line_only() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 946, cfg).unwrap();
    let f = mw_player::cell_at(game.player().body.pos);
    let p = BlockPos::new(f.x + 2, f.y + 3, f.z);
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.05);
        if game.block(p).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // 沿 +x：秸秆炉、中继、四格空、中继、线缆、析谐炉。
    let along = |x: i32| BlockPos::new(p.x + coord(x) - 7, p.y, p.z);
    for x in -1..=9 {
        place(&mut game, along(x), "base:air");
    }
    let chest = BlockPos::new(along(0).x, p.y, p.z + 1);
    place(&mut game, along(0), "base:chaff_burner");
    place(&mut game, chest, "base:chest");
    place(&mut game, along(1), "base:beam_relay");
    place(&mut game, along(6), "base:beam_relay");
    place(&mut game, along(7), "base:cable");
    place(&mut game, along(8), "base:essence_furnace");
    frames(&mut game, 5);
    let (items, _) = mw_play::default_items().unwrap();
    let straw = items.id("straw").unwrap();
    game.chest_at(chest)
        .expect("箱子")
        .write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(straw, 64)));
    frames(&mut game, 50);
    assert_eq!(row(&mut game, along(1), "beam_link").as_deref(), Some("5"));
    let (beams, _) = game.spectacles();
    assert_eq!(beams.len(), 1, "接通的一段画一道光束");

    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv
        .set(0, Some(ItemStack::new(items.id("log").unwrap(), 20)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    place(&mut game, along(3), "base:stone");
    frames(&mut game, 30);
    game.put_input(&mut s, along(8), "log", 3).unwrap();
    frames(&mut game, 80);
    assert_eq!(
        row(&mut game, along(1), "beam_link").as_deref(),
        Some("beam_open")
    );
    assert_eq!(
        row(&mut game, along(8), "furnace").as_deref(),
        Some("no_power")
    );

    place(&mut game, along(3), "base:air");
    frames(&mut game, 300);
    assert_eq!(row(&mut game, along(8), "furnace").as_deref(), Some("idle"));
}
