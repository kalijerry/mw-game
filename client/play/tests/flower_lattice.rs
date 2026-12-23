//! 元胞阵（单机）：活格是真方块，按代生死写回世界，成熟后给析谐炉供电。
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

fn alive(game: &mut VoxelGame, at: BlockPos) -> bool {
    game.block(at) == game.registry().lookup("base:lattice_cell")
}

#[test]
fn cells_live_die_and_power_a_furnace() {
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
    for x in -6..=6 {
        for z in -6..=6 {
            for y in 0..=1 {
                place(
                    &mut game,
                    BlockPos::new(p.x + x, p.y + y, p.z + z),
                    "base:air",
                );
            }
        }
    }
    let cell = |x: i32, z: i32| BlockPos::new(p.x + coord(x), p.y + 1, p.z + coord(z));
    place(&mut game, p, "base:lattice_core");
    place(&mut game, BlockPos::new(p.x + 1, p.y, p.z), "base:cable");
    let furnace = BlockPos::new(p.x + 2, p.y, p.z);
    place(&mut game, furnace, "base:essence_furnace");
    // 一个静物（2×2）和一个摆动物（三连）。
    for (x, z) in [
        (-4, -4),
        (-3, -4),
        (-4, -3),
        (-3, -3),
        (2, 3),
        (3, 3),
        (4, 3),
    ] {
        place(&mut game, cell(x, z), "base:lattice_cell");
    }
    // 一代 5 秒，起点随游戏时间：等到第一代走完，摆动物竖起来。
    for _ in 0..80 {
        frames(&mut game, 1);
        if row(&mut game, p, "lattice_gen").as_deref() == Some("1") {
            break;
        }
    }
    frames(&mut game, 2);
    assert_eq!(row(&mut game, p, "lattice_gen").as_deref(), Some("1"));
    assert!(alive(&mut game, cell(3, 2)) && alive(&mut game, cell(3, 4)));
    assert!(!alive(&mut game, cell(2, 3)) && !alive(&mut game, cell(4, 3)));
    assert!(alive(&mut game, cell(-4, -4)));

    // 静物满 5 代后产能。
    frames(&mut game, 250);
    assert_eq!(row(&mut game, p, "lattice_mature").as_deref(), Some("5"));
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv
        .set(0, Some(ItemStack::new(items.id("log").unwrap(), 20)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, furnace, "log", 3).unwrap();
    frames(&mut game, 20);
    assert_ne!(
        row(&mut game, furnace, "furnace").as_deref(),
        Some("no_power")
    );
}
