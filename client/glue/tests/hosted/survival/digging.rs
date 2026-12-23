//! 生存与创造下的挖和放：进背包、扣不扣数、副手、哪些手持物不让副手放置。
use crate::{creative, look_down, right_click, world, World};
use mw_items::{ItemStack, PlayerInv};
use mw_net_glue::Stepper;
use mw_play::{Hand, Mode, Survival};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 脚边那格地面。
fn ground(b: &Stepper) -> BlockPos {
    b.at(1, -1, 0)
}

/// 对准脚边地面的顶面。
fn aim_ground(b: &mut Stepper) {
    b.aim([1.5, 0., 0.5]);
}

fn attack_once(b: &mut Stepper) {
    b.frame(FrameInput {
        attack_held: true,
        ..Default::default()
    });
    b.settle().unwrap();
}

#[test]
fn digging_fills_the_backpack() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 挖正脚下的泥土，人跟着落进坑里捡起来。
    b.set([0, -1, 0], "base:dirt").unwrap();
    look_down(b);
    assert_eq!(b.count("dirt"), 0);
    b.dig([0, -1, 0]).unwrap();
    b.beats_until("挖到的方块进背包", 100, |b| b.count("dirt") >= 1)
        .unwrap();
}

/// 拿着两块泥土对地面右键一次，返回剩几块。
fn place_dirt(mode: Mode) -> u32 {
    let mut w = world(2026);
    let b = &mut w.bench;
    if mode == Mode::Creative {
        creative(b);
    }
    b.hold("dirt", 2).unwrap();
    aim_ground(b);
    let above = b.at(1, 0, 0);
    right_click(b, above);
    assert_eq!(b.game.block(above), Some(b.block_id("base:dirt")));
    b.beats(10).unwrap();
    b.count("dirt")
}

#[test]
fn placing_consumes_the_held_item_only_in_survival() {
    assert_eq!(place_dirt(Mode::Survival), 1);
    assert_eq!(place_dirt(Mode::Creative), 2);
}

#[test]
fn creative_digs_for_nothing_and_places_for_free() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    b.hold("stone", 64).unwrap();
    aim_ground(b);
    b.dig([1, -1, 0]).unwrap();
    b.beats(20).unwrap();
    assert_eq!(b.count("stone"), 64);
    b.aim([1.5, -1., 0.5]);
    let hole = ground(b);
    right_click(b, hole);
    assert_eq!(b.game.block(hole), Some(b.block_id("base:stone")));
    b.beats(10).unwrap();
    assert_eq!(b.count("stone"), 64);
}

#[test]
fn creative_breaks_in_one_frame_without_drops() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    aim_ground(b);
    let at = ground(b);
    attack_once(b);
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(AIR), "创造模式一帧就破");
    b.beats(20).unwrap();
    let carried = b.inv.inv.slots().iter().chain(b.inv.pack.slots());
    assert_eq!(carried.flatten().count(), 0, "创造模式破坏不掉落");
    assert_eq!(b.game.loose_items().count(), 0);
}

#[test]
fn bindings_and_main_hand_items_that_block_offhand_placement() {
    let World { bench: b, .. } = &world(2026);
    let (items, bindings) = (&b.items, b.game.bindings());
    let id = |key: &str| items.id(key).expect(key);
    let block = |name: &str| b.game.registry().lookup(name).expect(name);
    let dirt = bindings.block_of(id("dirt")).expect("泥土能放置");
    assert_eq!(bindings.item_of(dirt), Some(id("dirt")));
    assert_eq!(bindings.block_of(id("iron_pick")), None);
    assert_eq!(bindings.item_of(block("base:stone")), Some(id("stone")));
    assert_eq!(bindings.drop_of(block("base:stone")), Some(id("cobble")));
    assert!(mw_play::is_weapon("iron_sword") && !mw_play::is_weapon("iron_ingot"));

    let mut inv = PlayerInv::new();
    inv.sync(items);
    inv.off.set(0, Some(ItemStack::new(id("dirt"), 2)));
    let held = [
        "bucket",
        "bucket_water",
        "bucket_lava",
        "flow_tool",
        "labeler",
        "berry",
    ];
    for key in held {
        inv.inv.set(0, Some(ItemStack::new(id(key), 1)));
        let s = Survival {
            inv: &mut inv,
            items,
            mode: Mode::Survival,
        };
        assert_eq!(s.placing(bindings), None, "主手拿 {key} 时不应退回副手放置");
    }
    inv.inv.set(0, Some(ItemStack::new(id("iron_pick"), 1)));
    let s = Survival {
        inv: &mut inv,
        items,
        mode: Mode::Survival,
    };
    assert_eq!(s.placing(bindings).expect("用副手").1, Hand::Off);
}
