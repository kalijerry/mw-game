//! 废城地图走一趟：取维修间物资、搭齿轮线、交料复电、修泵排水、检修道开通，中途关服再开。
use mw_net_glue::{Stepper, Window};
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_play::{SitePage, SiteValue, EXPEDITION_PRESET};
use mw_stream::StreamConfig;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{coord, BlockPos, AIR};

/// 机器命令：放入、加燃料、取出、设置。
const INSERT: u8 = 0;
const FUEL: u8 = 1;
const TAKE: u8 = 2;
const CHOOSE: u8 = 3;
const CONFIGURE: u8 = 6;

const Y: i32 = 65;

fn view() -> StreamConfig {
    StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..Default::default()
    }
}

/// 传到 `at` 南边两格处并等区块可读。
fn visit(b: &mut Stepper, at: BlockPos) {
    let line = format!("/tp {} {Y} {}", at.x as f64 + 0.5, at.z as f64 + 2.5);
    let seen = b.net.replies.len();
    b.command(line.clone(), |b| b.net.replies.len() > seen)
        .unwrap();
    let (ok, said) = b.net.replies[seen].clone();
    assert!(ok, "{line}: {said}");
    b.until("区块已加载", |b| {
        b.game.remote_ready() && b.game.block(at).is_some()
    })
    .unwrap();
    b.beats(5).unwrap();
}

/// 对 `at` 发一条机器命令，必须成功。
fn act(b: &mut Stepper, at: BlockPos, kind: u8, item: &str, n: u32) {
    let key = b.net.factory([at.x, at.y, at.z], kind, item, n);
    let key = key.expect("命令已发出");
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())), "{kind} {item}");
    b.beats(2).unwrap();
}

fn give(b: &mut Stepper, key: &str, n: u32) {
    let want = b.count(key) + n;
    b.command(format!("/give {key} {n}"), |b| b.count(key) >= want)
        .unwrap();
}

fn place(b: &mut Stepper, at: BlockPos, block: &str) {
    let id = b.block_id(block);
    let line = format!("/setblock {} {} {} {block}", at.x, at.y, at.z);
    b.command(line, |b| b.game.block(at) == Some(id)).unwrap();
}

fn is(b: &Stepper, at: BlockPos, block: &str) -> bool {
    b.game.block(at) == Some(b.block_id(block))
}

fn page(b: &mut Stepper, at: BlockPos) -> SitePage {
    let data = b.machine(at).unwrap().expect("应有页面");
    SitePage::decode(&data).expect("站点页面")
}

fn row(b: &mut Stepper, at: BlockPos, key: &str) -> SiteValue {
    let found = page(b, at).rows.into_iter().find(|r| r.0 == key);
    found.unwrap_or_else(|| panic!("没有行 {key}")).1
}

fn water(b: &mut Stepper, pump: BlockPos) -> u32 {
    let SiteValue::Text(level) = row(b, pump, "exp_water") else {
        panic!("水位应是数字");
    };
    level.parse().unwrap()
}

/// 箱里某种物品的件数。
fn in_chest(b: &mut Stepper, at: BlockPos, key: &str) -> u32 {
    let data = b.chest(at).unwrap().expect("那里是个箱子");
    b.game.install_remote_chest(at, &data).unwrap();
    let item = b.items.id(key).unwrap().0;
    let shared = b.game.chest_at(at).unwrap();
    let chest = shared.read().unwrap();
    chest.count_of(item)
}

#[test]
fn one_trip_through_the_district() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: EXPEDITION_PRESET.into(),
        ..NewWorldSpec::new(11)
    };
    create_world_with(&dir, &spec).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    let depot = BlockPos::new(-3, coord(Y), -6);
    let locker = BlockPos::new(9, coord(Y), -6);
    let pump = BlockPos::new(33, coord(Y), -6);
    let lamp = BlockPos::new(28, 67, 3);
    let gate = BlockPos::new(20, coord(Y), 0);
    let pool = BlockPos::new(19, 64, 0);

    // 维修间：物资经出货盘取走，只有一份。
    visit(&mut b, locker);
    assert!(is(&b, locker, "base:exp_locker"));
    b.beats(20).unwrap();
    let takes: Vec<(String, u32)> = page(&mut b, locker)
        .actions
        .iter()
        .filter_map(|a| mw_play::parse_take(&a.key))
        .map(|(i, n)| (i.to_owned(), n))
        .collect();
    assert_eq!(takes.len(), 10, "{takes:?}");
    for (item, n) in &takes {
        act(&mut b, locker, TAKE, item, *n);
    }
    b.beats(20).unwrap();
    let empty = row(&mut b, locker, "exp_locker");
    assert_eq!(empty, SiteValue::Key("locker_empty".into()));
    b.until("铁锭到手", |b| b.count("iron_ingot") == 24)
        .unwrap();
    // 这批物资够走完全程。
    for (key, n) in [
        ("chest", 2),
        ("pipe", 2),
        ("press", 1),
        ("cable", 1),
        ("generator", 1),
        ("coal", 8),
        ("iron_ingot", 15),
        ("wire", 8),
        ("glass", 1),
    ] {
        assert!(b.count(key) >= n, "{key} 不够 {n}");
    }
    // 清掉背包，之后每一步要多少给多少。
    b.command("/clear".into(), |b| {
        b.count("iron_ingot") == 0 && b.count("coal") == 0
    })
    .unwrap();

    // 齿轮线：原料箱、管、冲压机、管、成品箱，发电机经电缆供电。
    let at = |x| BlockPos::new(x, coord(Y), 6);
    let generator = BlockPos::new(2, coord(Y), 8);
    visit(&mut b, BlockPos::new(2, coord(Y), 2));
    for (pos, block) in [
        (at(0), "base:chest"),
        (at(1), "base:pipe_t0"),
        (at(2), "base:press"),
        (at(3), "base:pipe_t0"),
        (at(4), "base:chest"),
        (BlockPos::new(2, coord(Y), 7), "base:cable"),
        (generator, "base:generator"),
    ] {
        place(&mut b, pos, block);
    }
    b.beats(10).unwrap();
    // 流向指向 +x（成品箱）。
    act(&mut b, at(3), CONFIGURE, "arrow:0", 1);
    // 铁锭在冲压机里能做几种东西，先选齿轮。
    let data = b.machine(at(2)).unwrap().expect("冲压机应有窗口内容");
    let (_, inner) = mw_play::LockWindow::window(&data).unwrap();
    let gear = mw_play::MachineWindow::decode(inner)
        .unwrap()
        .recipes
        .iter()
        .find(|r| r.outputs.iter().any(|(k, _)| k.ends_with("gear")))
        .unwrap()
        .id;
    act(&mut b, at(2), CHOOSE, &format!("recipe:{gear}"), 1);
    give(&mut b, "coal", 8);
    act(&mut b, generator, FUEL, "coal", 8);
    b.until("煤进了发电机", |b| b.count("coal") == 0).unwrap();
    give(&mut b, "iron_ingot", 10);
    assert_eq!(in_chest(&mut b, at(0), "iron_ingot"), 0);
    let ingot = b.items.id("iron_ingot").unwrap();
    let slot = (0..b.inv.inv.len())
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == ingot))
        .expect("铁锭在背包里");
    let quick = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 10,
    };
    let source = at(0);
    b.slots(Window::Container([source.x, source.y, source.z]), &[quick])
        .unwrap();
    b.until("铁锭进了箱子", |b| b.count("iron_ingot") == 0)
        .unwrap();
    b.beats(1200).unwrap();
    assert_eq!(in_chest(&mut b, at(4), "gear"), 5, "10 铁锭出 5 齿轮");

    // 收货口：分批交，超额不收，交齐点灯。
    visit(&mut b, depot);
    visit(&mut b, lamp);
    assert!(is(&b, lamp, "base:exp_lamp_off"));
    visit(&mut b, depot);
    give(&mut b, "gear", 5);
    give(&mut b, "cable", 4);
    give(&mut b, "circuit", 1);
    act(&mut b, depot, INSERT, "gear", 2);
    assert_eq!(
        row(&mut b, depot, "exp_need_gear"),
        SiteValue::Text("2 / 3".into())
    );
    // 只差一件时交两件：只收差额。
    act(&mut b, depot, INSERT, "gear", 2);
    b.until("只收差额", |b| b.count("gear") == 2).unwrap();
    act(&mut b, depot, INSERT, "cable", 4);
    act(&mut b, depot, INSERT, "circuit", 1);
    visit(&mut b, lamp);
    b.beats(200).unwrap();
    b.sync(lamp).unwrap();
    assert!(is(&b, lamp, "base:exp_lamp_on"));

    // 泵站：交备件，抽水按游戏时间走，中途关服再开不丢。
    visit(&mut b, pump);
    assert_eq!(
        row(&mut b, pump, "exp_pump"),
        SiteValue::Key("broken".into())
    );
    give(&mut b, "iron_plate", 4);
    give(&mut b, "wire", 4);
    act(&mut b, pump, INSERT, "iron_plate", 4);
    act(&mut b, pump, INSERT, "gear", 2);
    act(&mut b, pump, INSERT, "wire", 4);
    b.beats(600).unwrap();
    assert_eq!(
        row(&mut b, pump, "exp_pump"),
        SiteValue::Key("pumping".into())
    );
    let mid = water(&mut b, pump);
    // 重开时要等出生点周围的区块到齐，先回到出生点附近再关服。
    visit(&mut b, locker);
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    visit(&mut b, pump);
    assert_eq!(
        row(&mut b, pump, "exp_pump"),
        SiteValue::Key("pumping".into())
    );
    let after = water(&mut b, pump);
    assert!(
        mid < 1200 && after <= mid,
        "读档后水位不回满：{mid} -> {after}"
    );
    visit(&mut b, lamp);
    assert!(is(&b, gate, "base:exp_sluice"));
    assert!(is(&b, pool, "base:water"));
    b.beats(2000).unwrap();
    b.sync(gate).unwrap();
    assert_eq!(b.game.block(gate), Some(AIR));
    assert_eq!(b.game.block(pool), Some(AIR));
    visit(&mut b, pump);
    assert_eq!(row(&mut b, pump, "exp_pump"), SiteValue::Key("open".into()));
}
