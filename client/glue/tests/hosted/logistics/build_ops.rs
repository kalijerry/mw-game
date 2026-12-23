//! 蓝图转向和批量套配方、指挥台下挖、区域建造器：从客户端这一头发出，看服务端认账的结果。
use crate::{creative, world};
use mw_command::{Area, POST_BLOCK};
use mw_crew::{Job, Order, DEPOT_BLOCK};
use mw_net_glue::Stepper;
use mw_play::build_tool::BuildCommand;
use mw_play::{recipe_item, LockWindow, MachineWindow, QuickReply};
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 工厂命令的线上编码：选配方。
const CHOOSE: u8 = 3;

/// 下一帧执行一条框选操作。
fn build(b: &mut Stepper, command: BuildCommand) {
    b.game.request_build(command);
    b.frame(FrameInput::default());
}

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

/// 服务端认账以后这一格是什么。
fn confirmed(b: &mut Stepper, pos: BlockPos, block: &str) {
    b.sync(pos).unwrap();
    let want = b.game.registry().lookup(block).unwrap_or(AIR);
    assert_eq!(b.game.block(pos), Some(want), "{pos:?} 应是 {block}");
}

/// 服务端那台机器的窗口。
fn window(b: &mut Stepper, pos: BlockPos) -> MachineWindow {
    let data = b.machine(pos).unwrap().expect("那里是机器");
    let (_, data) = LockWindow::window(&data).unwrap();
    MachineWindow::decode(data).unwrap()
}

#[test]
fn a_turned_blueprint_is_pasted_along_the_other_axis() {
    let mut w = world(101);
    let b = &mut w.bench;
    creative(b);
    b.set([-3, 1, 3], "base:stone").unwrap();
    b.set([-2, 1, 3], "base:dirt").unwrap();
    b.game.select_area(b.at(-3, 1, 3), b.at(-2, 1, 3));
    build(b, BuildCommand::Copy);
    build(b, BuildCommand::Rotate);
    b.hold("stone", 1).unwrap();
    b.hold("dirt", 1).unwrap();
    // 落点一带的草丛清掉，免得被当作占了格。
    for (x, z) in [(0, 2), (0, 3), (1, 2)] {
        b.set([x, 0, z], "base:air").unwrap();
    }
    b.beats(5).unwrap();
    b.aim([0.5, -0.02, 2.5]);
    build(b, BuildCommand::Paste);
    run(b, 100);
    // 原来沿 x 排的两块，转过 90 度后沿 z 排。
    let to = b.at(0, 0, 2);
    confirmed(b, to, "base:stone");
    confirmed(b, to.offset([0, 0, 1]), "base:dirt");
    confirmed(b, to.offset([1, 0, 0]), "base:air");
}

#[test]
fn a_copied_recipe_is_applied_to_every_machine_in_the_selection() {
    let mut w = world(7);
    let b = &mut w.bench;
    for x in 1..=3 {
        b.set([x, 0, -1], "base:press").unwrap();
    }
    b.beats(20).unwrap();
    let [first, second, third] = [1, 2, 3].map(|x| b.at(x, 0, -1));
    let id = window(b, first).recipes[0].id;
    let item = recipe_item(Some(id));
    b.net
        .factory([first.x, first.y, first.z], CHOOSE, &item, 1)
        .unwrap();
    b.settle().unwrap();

    // 流向扳手潜行右键复制第一台的配方。
    b.hold("flow_tool", 1).unwrap();
    b.aim([1.5, 0.99, -0.5]);
    b.frame(FrameInput {
        use_pressed: true,
        use_held: true,
        movement: MoveInput {
            sneak: true,
            ..Default::default()
        },
        ..Default::default()
    });
    // 桌面端问到机器内容后交给游戏，复制在这一步发生。
    let data = b.machine(first).unwrap();
    b.game.remote_quick(first, data.as_deref());
    b.game.select_area(second, third);
    build(b, BuildCommand::ApplyRecipe);
    run(b, 80);
    for at in [second, third] {
        assert_eq!(window(b, at).choice, Some(id), "{at:?}");
    }
}

#[test]
fn a_dig_order_from_the_command_post_is_carried_out() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([1, 0, -1], POST_BLOCK).unwrap();
    b.set([2, 0, -1], DEPOT_BLOCK).unwrap();
    for x in 3..=4 {
        b.set([x, 0, 2], "base:dirt").unwrap();
    }
    b.beats(10).unwrap();
    let (post, from) = (b.at(1, 0, -1), b.at(3, 0, 2));
    let area = Area {
        min: [from.x, from.z],
        max: [from.x + 1, from.z],
    };
    let order = Order::Work(vec![(area, Job::Dig(1))]);
    assert!(b.game.request_crew([post.x, post.y, post.z], order));
    b.frame(FrameInput::default());
    b.beats(400).unwrap();
    for at in [from, from.offset([1, 0, 0])] {
        confirmed(b, at, "base:air");
    }
}

#[test]
fn the_area_builder_clears_the_selection_and_sneak_puts_it_back() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    for x in 2..=3 {
        b.set([x, 0, -2], "base:dirt").unwrap();
    }
    let (from, to) = (b.at(2, 0, -2), b.at(3, 0, -2));
    b.hold("area_builder_l1", 1).unwrap();
    for (sneak, block) in [(false, "base:air"), (true, "base:dirt")] {
        // 服务端对连续施工有冷却。
        b.beats(40).unwrap();
        b.game.select_area(from, to);
        b.frame(FrameInput {
            use_pressed: true,
            movement: MoveInput {
                sneak,
                ..Default::default()
            },
            ..Default::default()
        });
        b.settle().unwrap();
        for at in [from, to] {
            confirmed(b, at, block);
        }
    }
}
