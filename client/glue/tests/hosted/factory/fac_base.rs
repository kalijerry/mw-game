//! G3 端到端闭环：造熔炉、冶炼铁锭和木炭、合火把与床、睡觉绑定重生点、死亡遗物箱、
//! 床边重生、存读档核对。进食回饱腹见 `network/tests/live_life_eat.rs`。
use crate::kit::held;
use crate::{view, world};
use mw_items::{Grid, ItemStack};
use mw_net_glue::{Stepper, Window};
use mw_play::{TimeOfDay, FURNACE_FUEL_SLOT};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

fn craft_once(dim: usize, cells: &[(usize, &str)]) -> (String, u32) {
    let (items, recipes) = mw_play::default_items().unwrap();
    let mut grid = Grid::new(dim, dim);
    for &(slot, key) in cells {
        let stack = ItemStack::new(items.id(key).unwrap(), 1);
        grid.cells.set(slot, Some(stack));
    }
    let made = grid.craft_once(&items, &recipes).expect("应匹配并合成配方");
    (items.get(made.item).key.clone(), made.count)
}

fn op(region: Region, kind: u8, slot: usize) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 1,
    }
}

/// 把一个 `item` 放进熔炉的 `slot` 格。
fn load(b: &mut Stepper, at: BlockPos, slot: usize, item: &str) {
    b.hold(item, 1).unwrap();
    let id = b.items.id(item).unwrap();
    let from = (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
        .unwrap_or_else(|| panic!("背包里没有 {item}"));
    let ops = [
        op(Region::Player, KIND_CLICK, from),
        op(Region::Machine, KIND_CLICK, slot),
    ];
    b.slots(Window::Furnace([at.x, at.y, at.z]), &ops).unwrap();
}

/// 服务端熔炉此刻的成品。
fn output(b: &mut Stepper, at: BlockPos) -> Option<mw_items::ItemId> {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应是熔炉");
    b.game.install_remote_furnace(at, &data).unwrap();
    let furnace = b.game.furnace_at(at).expect("那里应是熔炉");
    let f = furnace.read().unwrap();
    f.output.map(|s| s.item)
}

/// 自杀，返回遗物箱位置。
fn die(b: &mut Stepper) -> BlockPos {
    b.net.died = None;
    b.command("/kill".into(), |b| {
        b.net.died.is_some() && b.game.vitals_view().dead
    })
    .unwrap();
    let (_, relic) = b.net.died.take().unwrap();
    relic.expect("应生成遗物箱")
}

/// 重生，应落在 `bed` 的床顶。
fn respawn(b: &mut Stepper, bed: BlockPos) {
    assert!(b.game.request_remote_respawn(), "应可重生");
    let (x, z) = (bed.x as f64 + 0.5, bed.z as f64 + 0.5);
    b.until("在床边重生", |b| {
        let p = b.game.player().body.pos;
        !b.game.vitals_view().dead && (p.x - x).hypot(p.z - z) < 0.1
    })
    .unwrap();
}

/// 半夜对着床右键，应跳到日出。
fn sleep(b: &mut Stepper) {
    b.command("/time set midnight".into(), |b| {
        b.game.environment_view().is_night
    })
    .unwrap();
    b.aim([2.5, 0.4, 0.5]);
    b.click().unwrap();
    b.until("跳到日出", |b| {
        let v = b.game.environment_view();
        v.phase_ms == TimeOfDay::Sunrise.phase_ms(v.day_length_ms)
    })
    .unwrap();
}

#[test]
fn end_to_end_g3_base_building_loop_survives_save_and_reload() {
    let mut w = world(42);
    let b = &mut w.bench;
    // 1. 合成并放置熔炉，冶炼木炭与铁锭。
    let cobble: Vec<_> = [0, 1, 2, 3, 5, 6, 7, 8].map(|i| (i, "cobble")).into();
    assert_eq!(craft_once(3, &cobble).0, "furnace");
    b.set([1, 0, -1], "base:furnace").unwrap();
    let fpos = b.at(1, 0, -1);
    let [charcoal, ingot] = ["charcoal", "iron_ingot"].map(|k| b.items.id(k).unwrap());
    load(b, fpos, 0, "log");
    load(b, fpos, FURNACE_FUEL_SLOT, "log");
    b.beats(80).unwrap();
    assert_eq!(output(b, fpos), Some(charcoal));
    b.slots(
        Window::Furnace([fpos.x, fpos.y, fpos.z]),
        &[op(Region::Machine, KIND_QUICK, 3)],
    )
    .unwrap();
    assert_eq!(output(b, fpos), None);
    load(b, fpos, 0, "iron_ore");
    b.beats(80).unwrap();
    assert_eq!(output(b, fpos), Some(ingot));

    // 2. 用木炭合成火把，在工作台合成床。
    let torches = craft_once(2, &[(0, "charcoal"), (2, "stick")]);
    assert_eq!(torches, ("torch".to_owned(), 4));
    let bed_cells = [
        (0, "fiber"),
        (1, "fiber"),
        (2, "fiber"),
        (3, "plank"),
        (4, "plank"),
        (5, "plank"),
    ];
    assert_eq!(craft_once(3, &bed_cells).0, "bed");

    // 3. 放床、夜晚入睡绑定重生点、带着火把死亡、在床边重生。
    let bed = b.at(2, 0, 0);
    b.set([2, 0, 0], "base:bed").unwrap();
    sleep(b);
    b.hold("torch", 4).unwrap();
    let relic = die(b);
    respawn(b, bed);
    b.until("重生后状态全满", |b| {
        let (v, h) = (b.game.vitals_view(), b.game.hunger_view());
        v.health == v.max_health && h.bar == h.max
    })
    .unwrap();

    // 4. 存档、重开核对：熔炉、遗物箱和床铺重生点都还在。
    let crate::World { bench, dir, _tmp } = w;
    bench.close(&dir).unwrap();
    let b = &mut Stepper::open(&dir, view()).unwrap();
    // 存档时炉子还在烧，读回来是发光的那个方块。
    let furnace = [b.block_id("base:furnace"), b.block_id("base:furnace_lit")];
    b.until("熔炉还在", |b| {
        b.game.block(fpos).is_some_and(|id| furnace.contains(&id))
    })
    .unwrap();
    output(b, fpos);
    assert_eq!(held(b, relic, "torch"), 4);
    // 空手死不出遗物箱，先拿一支火把。
    b.hold("torch", 1).unwrap();
    die(b);
    respawn(b, bed);
}
