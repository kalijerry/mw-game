//! 光束探测器和转台接信号电路（单机）：读数点灯，拉杆让转台转向。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, SiteValue, Survival, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn frames(game: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        game.frame(&Default::default(), 0.05);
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

fn lit(game: &VoxelGame, at: BlockPos) -> bool {
    let id = game.block(at).expect("已载入");
    game.registry().def(id).unwrap().name == "base:signal_lamp_on"
}

/// 打开一局并清出一块石板上的空地，返回空地原点。
fn open(seed: i64) -> (VoxelGame, BlockPos) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, seed, cfg).unwrap();
    let f = mw_player::cell_at(game.player().body.pos);
    let base = BlockPos::new(f.x, f.y + 4, f.z);
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.05);
        if game.block(base).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    for x in -6..=10 {
        for z in -2..=6 {
            // 只给信号线和灯垫地，免得挡住从下面往炉里放料的视线。
            let under = if z >= 1 { "base:stone" } else { "base:air" };
            place(&mut game, base.offset([x, -1, z]), under);
            place(&mut game, base.offset([x, 0, z]), "base:air");
        }
    }
    (game, base)
}

#[test]
fn the_detector_lights_a_lamp_while_power_flows() {
    let (mut game, base) = open(947);
    // 整条线靠近脚下，析谐炉要够得着。
    let at = |x: i32, z: i32| base.offset([x - 5, 0, z]);
    let chest = at(0, 1);
    for (p, name) in [
        (at(0, 0), "base:chaff_burner"),
        (chest, "base:chest"),
        (at(1, 0), "base:beam_relay"),
        (at(4, 0), "base:beam_detector"),
        (at(6, 0), "base:beam_relay"),
        (at(7, 0), "base:cable"),
        (at(8, 0), "base:essence_furnace"),
        (at(4, 1), "base:signal_wire"),
        (at(4, 2), "base:signal_lamp"),
    ] {
        place(&mut game, p, name);
    }
    frames(&mut game, 40);
    assert!(!lit(&game, at(4, 2)), "没电流不亮");

    let straw = game.items().id("straw").unwrap();
    game.chest_at(chest)
        .expect("箱子")
        .write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(straw, 64)));
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let log = ItemStack::new(items.id("log").unwrap(), 8);
    inv.inv.set(0, Some(log));
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut survival, at(8, 0), "log", 8).unwrap();
    let mut seen = false;
    for _ in 0..200 {
        frames(&mut game, 1);
        seen |= lit(&game, at(4, 2));
    }
    assert!(seen, "送电时探测器点灯");
    assert!(row(&mut game, at(4, 0), "beam_signal").is_some());
}

#[test]
fn a_pulse_turns_the_turntable_to_the_next_direction() {
    let (mut game, base) = open(948);
    let at = |x: i32, z: i32| base.offset([x, 0, z]);
    for (p, name) in [
        (at(3, 0), "base:beam_turntable"),
        (at(5, 0), "base:beam_relay"),
        (at(3, 4), "base:beam_relay"),
    ] {
        place(&mut game, p, name);
    }
    frames(&mut game, 40);
    assert_eq!(row(&mut game, at(3, 0), "beam_link").as_deref(), Some("2"));

    // 拉杆要有东西垫着，否则会掉。
    place(&mut game, base.offset([2, -1, 0]), "base:stone");
    place(&mut game, at(2, 0), "base:lever_on");
    frames(&mut game, 60);
    assert_eq!(row(&mut game, at(3, 0), "beam_link").as_deref(), Some("4"));
    // 拉杆一直开着只算一次。
    frames(&mut game, 60);
    assert_eq!(row(&mut game, at(3, 0), "beam_link").as_deref(), Some("4"));
}
