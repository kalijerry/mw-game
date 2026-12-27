//! 新单机从点击开始的工厂工具测试（#3727）：
//! 手持加深件点抽屉柜、手持取芯钻点矿根取芯、手持名单卡切换吸物箱过滤。
use super::machine_kit::{frame, place};
use crate::kit::run_ms;
use crate::world;
use mw_mod_containers::Containers;
use mw_net_glue::{window_cmd, Stepper, Window};
use mw_play::{Action, LockWindow};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

/// 朝当前准星按一下右键并等服务端回执落定。
fn click_use(b: &mut Stepper) {
    let out = frame(
        b,
        FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        },
    );
    assert!(out.opened.is_none(), "工具右键不应开机器窗口");
    frame(b, FrameInput::default());
    b.settle().unwrap();
    b.beats(2).unwrap();
}

/// 服务端此刻在 `at` 处的箱子每格容量上限。
fn server_slot_cap(b: &mut Stepper, at: BlockPos) -> Option<u32> {
    let data = b.chest(at).unwrap().expect("应有箱子");
    let (_, inner) = LockWindow::window(&data).unwrap();
    let all = Containers::decode(inner, b.items.clone()).unwrap();
    all.get([at.x, at.y, at.z]).and_then(|c| c.slot_cap())
}

/// 服务端此刻在 `at` 处的箱子里某种物品的数量。
fn server_stored(b: &mut Stepper, at: BlockPos, key: &str) -> u32 {
    let data = b.chest(at).unwrap().expect("应有箱子");
    let (_, inner) = LockWindow::window(&data).unwrap();
    let all = Containers::decode(inner, b.items.clone()).unwrap();
    let id = b.items.id(key).unwrap();
    all.get([at.x, at.y, at.z]).map_or(0, |c| {
        c.slots()
            .iter()
            .flatten()
            .filter(|s| s.item == id)
            .map(|s| s.count)
            .sum()
    })
}

/// 地上某种物品的掉落总数。
fn ground_count(b: &Stepper, key: &str) -> u32 {
    let id = b.items.id(key).unwrap().0;
    b.game
        .loose_items()
        .filter(|d| d.item == id)
        .map(|d| d.count)
        .sum()
}

/// 把手上全部物品朝 +x 丢到吸物箱范围内（人站在原点够不着）。
fn toss(b: &mut Stepper, key: &str, count: u32) {
    b.hold(key, count).unwrap();
    b.aim([2.5, 2.5, 0.5]);
    let slot = b.inv.selected;
    let aim = b.game.throw_aim();
    let cmd = window_cmd(
        Action::Throw {
            from: mw_play::FROM_HELD,
            count,
            aim,
        },
        aim,
    )
    .unwrap();
    let k = b.net.command(cmd).unwrap();
    b.settle().unwrap();
    assert_eq!(
        b.net.outcomes.remove(&k),
        Some(Ok(())),
        "throw {key} x{count} from slot {slot} (held={:?}, count={})",
        b.inv.inv.get(slot),
        b.count(key)
    );
}

#[test]
fn clicks_depth_kit_upgrades_drawer_three_times_and_stops() {
    let mut w = world(3727);
    let b = &mut w.bench;
    let rel = [2, 1, 0];
    let at = place(b, rel, "base:drawer_convert");
    b.hold("drawer_depth_kit", 4).unwrap();
    assert_eq!(b.count("drawer_depth_kit"), 4);

    // 换算抽屉基础每格容量 2304；连装三个各加一份，到 9216。
    for step in 1..=3 {
        b.aim(rel.map(|v| v as f32 + 0.5));
        click_use(b);
        let left = 4 - step;
        b.until("加深件扣一件", |b| {
            b.count("drawer_depth_kit") == left
        })
        .unwrap();
        assert_eq!(server_slot_cap(b, at), Some(2304 * (1 + step)));
    }

    // 第四个装不上：手里还剩一件，容量仍是 9216。
    b.aim(rel.map(|v| v as f32 + 0.5));
    click_use(b);
    b.beats(4).unwrap();
    assert_eq!(b.count("drawer_depth_kit"), 1);
    assert_eq!(server_slot_cap(b, at), Some(9216));
}

#[test]
fn clicks_core_drill_on_ore_root_gives_region_sample() {
    let mut w = world(3728);
    let b = &mut w.bench;
    let rel = [2, 1, 0];
    b.set(rel, "base:ore_root_0").unwrap();
    b.beats(2).unwrap();
    b.hold("core_drill_t3", 1).unwrap();
    assert_eq!(b.count("region_sample_t3"), 0);

    b.aim(rel.map(|v| v as f32 + 0.5));
    click_use(b);
    b.until("取得同级区域样本", |b| {
        b.count("region_sample_t3") == mw_factory_host::CORE_SAMPLE_COUNT
    })
    .unwrap();
}

#[test]
fn clicks_vacuum_card_sets_filter_then_clears_it() {
    let mut w = world(3729);
    let b = &mut w.bench;
    let rel = [0, 1, 3];
    let at = place(b, rel, "base:chest_vacuum");

    // 往吸物箱里放一块石头作样品。
    b.hold("stone", 1).unwrap();
    let stone_id = b.items.id("stone").unwrap();
    let slot = (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == stone_id))
        .unwrap();
    let op = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 1,
    };
    b.slots(Window::Container([at.x, at.y, at.z]), &[op])
        .unwrap();
    assert_eq!(server_stored(b, at, "stone"), 1);

    // 首次手持名单卡右键吸物箱：按箱内样品设为只吸石头。
    b.hold("filter_card", 1).unwrap();
    b.aim(rel.map(|v| v as f32 + 0.5));
    click_use(b);
    assert_eq!(b.count("filter_card"), 1, "名单卡不消耗");

    // 丢出石头和铁矿：只有石头被吸进箱子，铁矿留在地上。
    toss(b, "iron_ore", 2);
    toss(b, "stone", 2);
    run_ms(b, 3_000);
    assert_eq!(server_stored(b, at, "stone"), 3);
    assert_eq!(server_stored(b, at, "iron_ore"), 0);
    assert_eq!(ground_count(b, "iron_ore"), 2);

    // 再次手持名单卡右键吸物箱：清除过滤，铁矿被吸进去。
    b.hold("filter_card", 1).unwrap();
    b.aim(rel.map(|v| v as f32 + 0.5));
    click_use(b);
    run_ms(b, 3_000);
    assert_eq!(server_stored(b, at, "iron_ore"), 2);
    assert_eq!(ground_count(b, "iron_ore"), 0);
}

#[test]
fn grindstone_clicks_grind_one_piece_with_fines_and_reject_plates() {
    let mut w = world(5057);
    let b = &mut w.bench;
    place(b, [1, 0, -1], "base:grindstone");
    b.hold("copper_ore", 2).unwrap();
    b.aim([1.5, 0.99, -0.5]);
    click_use(b);
    b.until("一块矿磨出铜粉与碎粉", |b| {
        b.count("copper_ore") == 1 && b.count("copper_dust") == 1 && b.count("fines_copper") == 1
    })
    .unwrap();

    b.hold("ingot_tin", 2).unwrap();
    click_use(b);
    b.until("锭磨成一份粉", |b| {
        b.count("ingot_tin") == 1 && b.count("powder_tin") == 1
    })
    .unwrap();
    assert_eq!(b.count("fines_tin"), 0);

    b.hold("copper_plate", 1).unwrap();
    click_use(b);
    assert_eq!(b.count("copper_plate"), 1);
    assert_eq!(b.count("copper_dust"), 1);
    assert_eq!(b.count("fines_copper"), 1);
}

#[test]
fn grindstone_full_bag_reuses_the_hand_but_never_loses_fines() {
    let mut w = world(5058);
    let b = &mut w.bench;
    place(b, [1, 0, -1], "base:grindstone");
    b.hold("iron_ingot", 1).unwrap();
    let ingot = b.inv.selected;
    b.hold("ore_chunk_copper", 1).unwrap();
    let empty = b
        .inv
        .inv
        .slots()
        .iter()
        .chain(b.inv.pack.slots())
        .filter(|s| s.is_none())
        .count() as u32;
    b.command(format!("/give iron_pick {empty}"), |b| {
        b.count("iron_pick") == empty
    })
    .unwrap();
    b.aim([1.5, 0.99, -0.5]);
    // 扣原料只空出一格，整粉放得下、碎粉放不下，整次研磨取消。
    click_use(b);
    assert_eq!(b.count("ore_chunk_copper"), 1);
    assert_eq!(b.count("copper_dust"), 0);
    assert_eq!(b.count("fines_copper"), 0);
    // 同样是满包，锭只产出一种物品，能复用手里空出的格子。
    b.frame(FrameInput {
        slot_key: Some(ingot),
        ..Default::default()
    });
    b.settle().unwrap();
    click_use(b);
    b.until("满包时复用锭所在的格子", |b| {
        b.count("iron_ingot") == 0 && b.count("iron_dust") == 1
    })
    .unwrap();
}
