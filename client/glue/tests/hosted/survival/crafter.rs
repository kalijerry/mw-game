//! 自动合成器：记下配方后，漏斗按配方分料，料齐就做；改成按信号做后，拉杆每接通一次做一份。
use crate::kit::{fill, held, run_ms};
use crate::world;
use mw_net_glue::Stepper;
use mw_play::{recipe_memory, Action, ContainerOp};
use mw_world::BlockPos;

fn tell(b: &mut Stepper, at: BlockPos, kind: u8, count: u32) -> Result<(), String> {
    b.act(Action::Container {
        pos: [at.x, at.y, at.z],
        op: ContainerOp {
            kind,
            slot: 0,
            count,
        },
    })
}

/// 配方指令里的序号：做 `item` 的第一条能在合成器里做的配方。
fn number_of(b: &Stepper, item: &str) -> u32 {
    let id = b.items.id(item).unwrap();
    let recipes = b.game.recipes().all();
    let at = recipes
        .iter()
        .position(|r| r.output.item == id && r.fits_grid(3))
        .unwrap();
    at as u32 + 1
}

#[test]
fn a_remembered_recipe_sorts_mixed_supplies_and_keeps_making() {
    let mut w = world(7);
    let b = &mut w.bench;
    // 先放容器、选配方、装料，再搭漏斗：视线被挡住的容器服务端不让碰。
    b.set([2, 5, 0], "base:chest").unwrap();
    b.set([2, 3, 0], "base:crafter").unwrap();
    let (input, crafter, output) = (b.at(2, 5, 0), b.at(2, 3, 0), b.at(2, 1, 0));
    let torch = number_of(b, "torch");
    tell(b, crafter, recipe_memory::SET, torch).unwrap();
    // 一种料在前面摆满好几格，另一种也进得去。
    fill(b, input, "coal", 6);
    fill(b, input, "stick", 6);
    fill(b, input, "dirt", 2);
    b.set([2, 1, 0], "base:chest").unwrap();
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 16_000);
    assert_eq!(held(b, output, "torch"), 24, "六份料全做完");
    assert_eq!(held(b, crafter, "coal") + held(b, crafter, "stick"), 0);
    assert_eq!(held(b, input, "dirt"), 2, "用不上的料不收");

    // 换做法：按信号做。
    tell(b, crafter, recipe_memory::PULSE, 1).unwrap();
    b.set([2, 4, 0], "base:air").unwrap();
    b.set([2, 2, 0], "base:air").unwrap();
    fill(b, input, "coal", 2);
    fill(b, input, "stick", 2);
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 6_000);
    assert_eq!(held(b, crafter, "coal"), 2, "料进格等着");
    assert_eq!(held(b, output, "torch"), 24, "没有信号不做");
    // 拉杆要有东西垫着，不然会掉下来。
    b.set([3, 2, 0], "base:stone").unwrap();
    for made in [28, 32] {
        b.set([3, 3, 0], "base:lever_on").unwrap();
        run_ms(b, 4_000);
        assert_eq!(held(b, output, "torch"), made, "一直接通只做一份");
        b.set([3, 3, 0], "base:lever").unwrap();
        run_ms(b, 500);
    }

    // 清掉以后什么都不再收。
    tell(b, crafter, recipe_memory::SET, 0).unwrap();
    b.set([2, 4, 0], "base:air").unwrap();
    fill(b, input, "coal", 1);
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 3_000);
    assert_eq!(held(b, crafter, "coal"), 0);

    // 复制来的配方连做法一起套上。
    let paste = torch | recipe_memory::PASTE_PULSE;
    tell(b, crafter, recipe_memory::PASTE, paste).unwrap();
    b.set([3, 3, 0], "base:air").unwrap();
    run_ms(b, 3_000);
    assert_eq!(held(b, crafter, "coal"), 1, "套上后重新收料");
    assert_eq!(held(b, output, "torch"), 32, "按信号做，没信号不动");
}

fn memory_of(b: &mut Stepper, at: BlockPos) -> Option<mw_play::CrafterMemory> {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap()?;
    let (_, raw) = mw_play::LockWindow::window(&data).unwrap();
    b.game.install_remote_chest(at, raw).unwrap();
    b.game.chest_at(at)?.read().unwrap().memory().cloned()
}

fn pump_chest(b: &mut Stepper) -> bool {
    b.frame(mw_player::FrameInput::default());
    let mut acted = false;
    for (at, data) in std::mem::take(&mut b.net.chest_replies) {
        let pos = BlockPos::new(at[0], at[1], at[2]);
        let reply = b.game.remote_quick_chest(pos, data.as_deref());
        match reply {
            mw_play::QuickReply::Container { op, .. } => {
                b.act(Action::Container { pos: at, op }).unwrap();
                acted = true;
            }
            mw_play::QuickReply::Done { .. } => acted = true,
            mw_play::QuickReply::Open => {}
        }
    }
    acted
}

fn craft_id(b: &Stepper, item: &str) -> String {
    let id = b.items.id(item).unwrap();
    b.game
        .recipes()
        .all()
        .iter()
        .find(|r| r.output.item == id && r.fits_grid(3))
        .unwrap()
        .id
        .clone()
}

#[test]
fn switching_recipe_returns_surplus_to_bag_and_leaves_overflow_for_hopper() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([2, 3, 0], "base:crafter").unwrap();
    b.set([2, 1, 0], "base:chest").unwrap();
    b.set([2, 5, 0], "base:chest").unwrap();
    let (input, crafter, output) = (b.at(2, 5, 0), b.at(2, 3, 0), b.at(2, 1, 0));
    let torch = number_of(b, "torch");
    let stick = number_of(b, "stick");
    tell(b, crafter, recipe_memory::SET, torch).unwrap();
    // 按信号做，先通过漏斗送进煤和木棍。
    tell(b, crafter, recipe_memory::PULSE, 1).unwrap();
    fill(b, input, "coal", 6);
    fill(b, input, "stick", 3);
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 8_000);
    assert_eq!(held(b, crafter, "coal"), 6);
    assert_eq!(held(b, crafter, "stick"), 3);
    b.set([2, 4, 0], "base:air").unwrap();

    // 背包有空位：换到木棍配方时煤和木棍全部退回背包。
    let coal_before = b.count("coal");
    let stick_before = b.count("stick");
    tell(b, crafter, recipe_memory::SET, stick).unwrap();
    b.sync(crafter).unwrap();
    assert_eq!(held(b, crafter, "coal"), 0);
    assert_eq!(held(b, crafter, "stick"), 0);
    assert_eq!(b.count("coal"), coal_before + 6);
    assert_eq!(b.count("stick"), stick_before + 3);
    assert_eq!(memory_of(b, crafter).unwrap().recipe, craft_id(b, "stick"));

    // 切回火把配方并装入 10 个煤，然后把背包塞到只剩 4 个煤的空位。
    tell(b, crafter, recipe_memory::SET, torch).unwrap();
    fill(b, input, "coal", 10);
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 10_000);
    assert_eq!(held(b, crafter, "coal"), 10);
    b.set([2, 4, 0], "base:air").unwrap();

    b.command("/clear".into(), |b| {
        b.inv.inv.slots().iter().all(Option::is_none)
    })
    .unwrap();
    let empty = b.inv.inv.slots().len();
    let dirt_need = (empty - 1) as u32 * 64;
    b.command("/give coal 60".into(), |b| b.count("coal") == 60)
        .unwrap();
    if dirt_need > 0 {
        b.command(format!("/give dirt {dirt_need}"), |b| {
            b.count("dirt") == dirt_need
        })
        .unwrap();
    }
    b.beats(2).unwrap();
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    tell(b, crafter, recipe_memory::SET, stick).unwrap();
    b.until("只退回背包放得下的 4 个煤", |b| {
        b.count("coal") == 64
    })
    .unwrap();
    assert_eq!(held(b, crafter, "coal"), 6, "放不下的 6 个煤留在格里");
    run_ms(b, 8_000);
    assert_eq!(held(b, crafter, "coal"), 0);
    assert_eq!(held(b, output, "coal"), 6, "漏斗把留下的煤全抽走");
}

#[test]
fn wrench_copies_and_pastes_crafter_recipe_and_batch_applies() {
    use mw_play::build_tool::BuildCommand;
    use mw_player::{FrameInput, MoveInput};
    let mut w = world(7);
    let b = &mut w.bench;
    let (a, dst, batch) = (b.at(1, 0, -1), b.at(2, 0, -1), b.at(3, 0, -1));
    b.set([1, 0, -1], "base:crafter").unwrap();
    b.set([2, 0, -1], "base:crafter").unwrap();
    b.set([3, 0, -1], "base:crafter").unwrap();
    b.set([4, 0, -1], "base:stone").unwrap();
    b.beats(5).unwrap();
    let torch = number_of(b, "torch");
    let torch_id = craft_id(b, "torch");
    tell(
        b,
        a,
        recipe_memory::PASTE,
        torch | recipe_memory::PASTE_PULSE,
    )
    .unwrap();
    b.hold("flow_tool", 1).unwrap();
    b.sync(a).unwrap();
    b.sync(dst).unwrap();
    b.sync(batch).unwrap();

    // 潜行右键复制第一台合成器配方和做法。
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
    b.until("复制合成器配方", pump_chest).unwrap();

    // 右键第二台合成器粘贴（对准顶面，避免射线被第一台挡住）。
    b.aim([2.5, 0.99, -0.5]);
    b.frame(FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    });
    b.until("粘贴合成器配方", pump_chest).unwrap();
    b.settle().unwrap();
    let got = memory_of(b, dst).expect("应已贴上配方");
    assert_eq!((got.recipe.as_str(), got.pulse), (torch_id.as_str(), true));

    // 批量套配方：只套到框里的合成器，不影响石头。
    b.game.select_area(batch, b.at(4, 0, -1));
    b.game.request_build(BuildCommand::ApplyRecipe);
    b.until("批量套配方", |b| {
        pump_chest(b);
        memory_of(b, batch).is_some()
    })
    .unwrap();
    let got = memory_of(b, batch).unwrap();
    assert_eq!((got.recipe.as_str(), got.pulse), (torch_id.as_str(), true));
}

#[test]
fn blueprint_copies_and_pastes_crafter_recipe_and_mode() {
    use mw_play::build_tool::BuildCommand;
    use mw_player::FrameInput;
    let mut w = world(101);
    let b = &mut w.bench;
    let from = b.at(-2, 1, 2);
    b.set([-2, 1, 2], "base:crafter").unwrap();
    b.set([-1, 1, 2], "base:stone").unwrap();
    b.beats(10).unwrap();
    let torch = number_of(b, "torch");
    let torch_id = craft_id(b, "torch");
    tell(
        b,
        from,
        recipe_memory::PASTE,
        torch | recipe_memory::PASTE_PULSE,
    )
    .unwrap();
    b.sync(from).unwrap();
    b.sync(b.at(-1, 1, 2)).unwrap();

    b.hold("crafter", 1).unwrap();
    b.hold("stone", 1).unwrap();
    b.game.select_area(from, b.at(-1, 1, 2));
    b.game.request_build(BuildCommand::Copy);
    b.frame(FrameInput::default());
    b.until("蓝图读到合成器配方", pump_chest).unwrap();
    b.game.request_build(BuildCommand::Rotate);
    b.frame(FrameInput::default());

    let to = b.at(0, 0, 2);
    b.aim([0.5, -0.02, 2.5]);
    b.game.request_build(BuildCommand::Paste);
    for _ in 0..160 {
        pump_chest(b);
        b.net.tick().unwrap();
    }
    b.settle().unwrap();
    let got = memory_of(b, to).expect("蓝图放下的合成器应带上配方");
    assert_eq!((got.recipe.as_str(), got.pulse), (torch_id.as_str(), true));
}
