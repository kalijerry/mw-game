//! 蓝图照抄朝东的整机：只记主格，有一格被占就整台不放，让开以后朝向不变（原单机用例，#3351）。
use crate::{creative, world};
use mw_net_glue::Stepper;
use mw_play::build_tool::BuildCommand;
use mw_play::i18n::tr_args;
use mw_play::QuickReply;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 走一帧；机器查询有回话时像桌面端一样交给游戏。
fn pump(b: &mut Stepper) {
    b.frame(FrameInput::default());
    let mut replies = std::mem::take(&mut b.net.replaced);
    replies.extend(b.net.machine.take());
    for (at, data) in replies {
        let pos = BlockPos::new(at[0], at[1], at[2]);
        if let QuickReply::Done { cmds, .. } = b.game.remote_quick(pos, data.as_deref()) {
            for c in cmds {
                b.net.factory(at, c.kind, &c.item, c.count).unwrap();
            }
        }
    }
}

fn run(b: &mut Stepper, frames: usize) {
    for _ in 0..frames {
        pump(b);
        b.net.tick().unwrap();
    }
    b.settle().unwrap();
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

#[test]
fn a_blueprint_copies_a_whole_machine_once_and_needs_room_for_all_of_it() {
    let mut w = world(101);
    let b = &mut w.bench;
    creative(b);
    // 两台要占的地方都清空。
    for x in -3..=2 {
        for y in 0..4 {
            for z in -1..=1 {
                b.set([x, y, z], "base:air").unwrap();
            }
        }
    }
    // 面朝西放下，机器正面朝东。
    let from = b.at(-2, 0, 0);
    let east = b.block_id("base:press_t3:east");
    b.hold("press_t3", 1).unwrap();
    b.aim([-1.5, -0.01, 0.5]);
    b.click().unwrap();
    b.until("整机放下", |b| {
        b.game.block(from) == Some(east) && b.game.machine_home(from.offset([0, 2, 1])) == from
    })
    .unwrap();

    let (min, max) = (from.offset([-1, 0, -1]), from.offset([0, 3, 1]));
    let bp = b.game.blueprint_copy(min, max).unwrap();
    assert_eq!(bp.cells.iter().filter(|c| **c > 0).count(), 1, "只记主格");
    b.game.select_area(min, max);
    build(b, BuildCommand::Copy);
    run(b, 100);

    // 服务端放置仍从背包里取。
    b.hold("press_t3", 1).unwrap();
    // 落点是框的最小角，主格在它东南一格。
    let home = b.at(2, 0, 0);
    let taken = home.offset([0, 2, 1]);
    b.set([2, 2, 1], "base:stone").unwrap();
    b.aim([1.5, -0.01, -0.5]);
    build(b, BuildCommand::Paste);
    assert!(b.notices.contains(&queued(0, 1)), "有一格被占就不放");
    b.set([2, 2, 1], "base:air").unwrap();
    b.aim([1.5, -0.01, -0.5]);
    build(b, BuildCommand::Paste);
    assert!(b.notices.contains(&queued(1, 0)), "{:?}", b.notices);
    run(b, 300);
    b.sync(home).unwrap();
    b.sync(taken).unwrap();
    assert_eq!(b.game.block(home), Some(east));
    assert_eq!(b.game.machine_home(taken), home, "补齐后朝向和原来一样");
}
