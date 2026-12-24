//! 框选复制一片方块和机器设置，在别处粘贴出一份：排活儿、走联机放置和工厂命令。
use crate::{creative, world};
use mw_net_glue::Stepper;
use mw_play::build_tool::BuildCommand;
use mw_play::i18n::tr_args;
use mw_play::{recipe_item, LockWindow, MachineWindow, QuickReply};
use mw_player::FrameInput;
use mw_world::body::cells_of;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 工厂命令的线上编码：选配方、设置管件。
const CHOOSE: u8 = 3;
const CONFIGURE: u8 = 6;

/// 走一帧；排着的机器查询有回话时，像桌面端一样交给游戏并发出它要的命令。
/// 返回这一帧是否处理了回话。
fn pump(b: &mut Stepper) -> bool {
    b.frame(FrameInput::default());
    let Some((at, data)) = b.net.machine.take() else {
        return false;
    };
    let pos = BlockPos::new(at[0], at[1], at[2]);
    if let QuickReply::Done { cmds, .. } = b.game.remote_quick(pos, data.as_deref()) {
        for c in cmds {
            let sent = b.net.factory(at, c.kind, &c.item, c.count);
            sent.expect("命令发得出去");
        }
    }
    true
}

/// 服务端那台机器的窗口。
fn window(b: &mut Stepper, pos: BlockPos) -> MachineWindow {
    let data = b.machine(pos).unwrap().expect("那里是机器");
    let (_, data) = LockWindow::window(&data).unwrap();
    MachineWindow::decode(data).unwrap()
}

/// 对机器发一条工厂命令，要求服务端认账。
fn factory(b: &mut Stepper, pos: BlockPos, kind: u8, item: &str) {
    let key = b.net.factory([pos.x, pos.y, pos.z], kind, item, 1);
    let key = key.expect("命令发得出去");
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())), "{item}");
}

/// 下一帧执行一条框选操作。
fn build(b: &mut Stepper, command: BuildCommand) {
    b.notices.clear();
    b.game.request_build(command);
    b.frame(FrameInput::default());
}

/// 提示“排了 `count` 格、跳过 `skipped` 格”。
fn queued(count: u32, skipped: u32) -> String {
    let (count, skipped) = (count.to_string(), skipped.to_string());
    let args = [("count", count.as_str()), ("skipped", skipped.as_str())];
    tr_args("play.build.queued", &args)
}

/// 服务端认账以后这一格是什么。
fn confirmed(b: &mut Stepper, pos: BlockPos, block: &str) {
    b.sync(pos).unwrap();
    let want = b.game.registry().lookup(block).unwrap_or(AIR);
    assert_eq!(b.game.block(pos), Some(want), "{pos:?} 应是 {block}");
}

#[test]
fn a_machine_and_its_recipe_are_pasted_elsewhere() {
    let mut w = world(101);
    let b = &mut w.bench;
    b.set([-2, 1, 2], "base:crusher").unwrap();
    b.set([-1, 1, 2], "base:stone").unwrap();
    b.beats(20).unwrap();
    let from = b.at(-2, 1, 2);
    let recipe = window(b, from).recipes[0].id;
    factory(b, from, CHOOSE, &recipe_item(Some(recipe)));
    factory(b, from, CONFIGURE, "faces:5");
    b.beats(5).unwrap();
    let set = window(b, from);
    assert_eq!((set.choice, set.faces), (Some(recipe), 5));

    // 创造模式粘贴不核对背包、不受进度限制；服务端放置仍从背包里取。
    creative(b);
    b.hold("crusher", 1).unwrap();
    b.hold("stone", 1).unwrap();
    b.game.select_area(from, from.offset([1, 0, 0]));
    build(b, BuildCommand::Copy);
    let copied = tr_args("play.build.copied", &[("count", "2")]);
    assert!(b.notices.contains(&copied), "{:?}", b.notices);
    b.until("读到设置", pump).unwrap();

    let to = b.at(0, 0, 2);
    b.aim([0.5, -0.02, 2.5]);
    build(b, BuildCommand::Paste);
    assert!(b.notices.contains(&queued(2, 0)), "{:?}", b.notices);
    // 放下以后隔一会儿才问机器，认不出还会重问。
    for _ in 0..300 {
        pump(b);
        b.net.tick().unwrap();
    }
    b.settle().unwrap();
    confirmed(b, to, "base:crusher");
    confirmed(b, to.offset([1, 0, 0]), "base:stone");
    let pasted = window(b, to);
    assert_eq!((pasted.choice, pasted.faces), (Some(recipe), 5));

    // 目标里已有东西的格子跳过，不覆盖。
    b.aim([-0.5, -0.02, 2.5]);
    build(b, BuildCommand::Paste);
    assert!(b.notices.contains(&queued(1, 1)), "{:?}", b.notices);
    b.settle().unwrap();
    confirmed(b, to, "base:crusher");
}

#[test]
fn a_whole_machine_with_a_blocked_footprint_is_reported_as_skipped() {
    let mut w = world(101);
    let b = &mut w.bench;
    creative(b);
    let settler = b.block_id("base:water_settler_t4");
    let from = b.at(-3, 4, 4);
    b.game.select_area(from, from);
    b.set([-3, 4, 4], "base:water_settler_t4").unwrap();
    build(b, BuildCommand::Copy);
    b.until("读到设置", pump).unwrap();
    // 主格空着，只挡住整机占的另一格。
    let to = b.at(3, 0, 3);
    let other = cells_of(b.game.registry(), to, settler).next();
    let other = other.expect("这台占不止一格");
    let line = format!("/setblock {} {} {} base:stone", other.x, other.y, other.z);
    let stone = b.block_id("base:stone");
    b.command(line, |b| b.game.block(other) == Some(stone))
        .unwrap();
    b.aim([3.5, -0.02, 3.5]);
    build(b, BuildCommand::Paste);
    assert!(b.notices.contains(&queued(0, 1)), "{:?}", b.notices);
}

#[test]
fn survival_paste_takes_items_and_reports_what_is_missing() {
    let mut w = world(101);
    let b = &mut w.bench;
    for x in -1..=1 {
        b.set([x, 2, 2], "base:stone").unwrap();
    }
    b.game.select_area(b.at(-1, 2, 2), b.at(1, 2, 2));
    build(b, BuildCommand::Copy);
    b.hold("stone", 2).unwrap();
    b.aim([-0.5, -0.02, 2.5]);
    build(b, BuildCommand::Paste);
    assert!(b.notices.contains(&queued(2, 0)), "{:?}", b.notices);
    let stone = b.items.id("stone").unwrap();
    let list = format!("{} ×1", b.items.get(stone).name);
    let missing = tr_args("play.build.missing", &[("list", &list)]);
    assert!(b.notices.contains(&missing), "{:?}", b.notices);
    b.until("扣掉两块", |b| b.count("stone") == 0).unwrap();
    b.settle().unwrap();
    for (x, block) in [(-1, "base:stone"), (0, "base:stone"), (1, "base:air")] {
        let pos = b.at(x, 0, 2);
        confirmed(b, pos, block);
    }
}

/// 整机在蓝图里只记主格，放下去要补齐成整台（#3812）。`/setblock` 同样。
#[test]
fn a_pasted_whole_machine_takes_all_its_cells_and_costs_one_item() {
    let mut w = world(101);
    let b = &mut w.bench;
    let from = b.at(-4, 1, 2);
    b.set([-4, 1, 2], "base:press_t3:east").unwrap();
    b.beats(20).unwrap();
    let cells: Vec<_> = {
        let reg = b.game.registry();
        let id = b.game.block(from).unwrap();
        mw_world::body::cells_of(reg, from, id).collect()
    };
    assert!(!cells.is_empty());
    for &cell in &cells {
        b.sync(cell).unwrap();
        assert_eq!(b.game.machine_home(cell), from, "/setblock 补齐：{cell:?}");
    }

    b.hold("press_t3", 1).unwrap();
    b.game.select_area(from, from);
    build(b, BuildCommand::Copy);
    b.until("读到设置", pump).unwrap();
    let to = b.at(2, 1, 2);
    b.set([2, 0, 2], "base:stone").unwrap();
    b.aim([2.5, 0.98, 2.5]);
    build(b, BuildCommand::Paste);
    for _ in 0..100 {
        pump(b);
        b.net.tick().unwrap();
    }
    b.settle().unwrap();
    let moved = [to.x - from.x, to.y - from.y, to.z - from.z].map(|v| v as i32);
    for cell in cells.iter().map(|c| c.offset(moved)) {
        b.sync(cell).unwrap();
        assert_eq!(b.game.machine_home(cell), to, "粘贴补齐：{cell:?}");
    }
    assert_eq!(b.game.block(to), b.game.block(from), "朝向和原来一样");
    assert_eq!(b.count("press_t3"), 0, "整机只扣一份");
}

/// 创造模式粘贴伸到够不着的地方，人不动也整块放完（#3519）。整机连占位一起放。
#[test]
fn a_creative_paste_reaching_far_away_lands_without_walking_over() {
    let mut w = world(101);
    let b = &mut w.bench;
    creative(b);
    for x in -8..=8 {
        b.set([x, 1, -3], "base:stone").unwrap();
    }
    b.set([9, 1, -3], "base:press_t3").unwrap();
    // 落点一带的地形高低不平，先清空。
    for x in 1..=20 {
        for y in 0..=2 {
            for z in 3..=5 {
                b.set([x, y, z], "base:air").unwrap();
            }
        }
    }
    b.beats(20).unwrap();
    b.game.select_area(b.at(-8, 1, -3), b.at(9, 1, -3));
    build(b, BuildCommand::Copy);
    b.until("读到设置", pump).unwrap();
    b.set([1, -1, 3], "base:stone").unwrap();
    b.aim([1.5, -0.02, 3.5]);
    build(b, BuildCommand::Paste);
    let far: Vec<_> = (1..=17).map(|x| b.at(x, 0, 3)).collect();
    let press = b.at(18, 0, 3);
    let stone = b.block_id("base:stone");
    b.until("远处整块放完", |b| {
        pump(b);
        far.iter().all(|&p| b.game.block(p) == Some(stone)) && b.game.machine_home(press) == press
    })
    .unwrap();
}
