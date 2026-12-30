//! 经本地服务核对右键放置的预测与权威结果。

use crate::{feet, world};
use mw_net_glue::{translate_each, window_cmd, Stepper, Window};
use mw_play::{FrameOutput, Mode, RemoteCmd, Survival};
use mw_player::FrameInput;
use mw_ui::creative_screen::CreativeScreen;
use mw_ui::slot_ops::PALETTE_GIVE;
use mw_ui::{Button, Data, Key, Rect, UiEvent};
use mw_world::{BlockPos, AIR};

fn place() -> FrameInput {
    FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    }
}

fn enter_creative(b: &mut Stepper) {
    let before = b.net.replies.len();
    b.command("/gamemode creative".into(), |b| {
        b.net.replies.len() > before
    })
    .unwrap();
    assert!(b.net.replies[before].0, "{:?}", b.net.replies[before]);
    b.mode = Mode::Creative;
}

fn take_from_palette(b: &mut Stepper, key: &str) {
    let item = b.items.id(key).unwrap();
    let take = b
        .net
        .command(RemoteCmd::Palette {
            item: item.0,
            button: PALETTE_GIVE,
        })
        .unwrap();
    b.until("创造物品栏取物到手", |b| {
        b.inv.held().is_some_and(|s| s.item == item)
    })
    .unwrap();
    assert_eq!(b.net.outcomes.remove(&take), Some(Ok(())));
}

fn server_block(b: &Stepper, at: BlockPos) -> String {
    b.net
        .stage(move |scene| scene.block([at.x, at.y, at.z]).unwrap())
        .unwrap()
        .unwrap()
}

/// 走完一帧并交出操作，回话留到测试主动收取。
fn frame_and_send(b: &mut Stepper, input: &FrameInput) -> FrameOutput {
    let mut hand = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let out = b.game.frame_with(input, 0.05, &mut hand);
    b.net.send(&mut b.game, 0.05);
    out
}

fn assert_placed(b: &mut Stepper, cells: &[BlockPos], name: &str) {
    assert_eq!(b.net.outcomes.len(), cells.len(), "{:?}", b.net.outcomes);
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "{:?}",
        b.net.outcomes
    );
    let block = b.block_id(name);
    for &at in cells {
        assert_eq!(server_block(b, at), name);
        b.sync(at).unwrap();
        assert_eq!(b.game.block(at), Some(block));
    }
}

#[test]
fn water_plant_from_palette_stays_unplaced_on_dry_ground() {
    let mut w = world(7);
    let b = &mut w.bench;
    enter_creative(b);
    let at = b.at(0, 0, -2);
    let support = b.at(0, -1, -2);
    b.aim([0.5, 0.0, -1.5]);
    take_from_palette(b, "sea_grass");
    b.net.outcomes.clear();

    let dry = b.frame_out(place());
    assert_eq!(
        dry.target.unwrap().cell.to_array(),
        [support.x, support.y, support.z]
    );
    b.settle().unwrap();
    assert_eq!(
        dry.placed, None,
        "干地上不能先画出水草：{:?}",
        b.net.outcomes
    );
    assert!(b.net.outcomes.is_empty(), "{:?}", b.net.outcomes);
    assert_eq!(server_block(b, at), "base:air");
    assert_eq!(b.game.block(at), Some(AIR));

    b.set([0, 0, -2], "base:water").unwrap();
    let grass = b.block_id("base:sea_grass");
    assert_eq!(b.frame_out(place()).placed, Some(at));
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.len(), 1, "{:?}", b.net.outcomes);
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "{:?}",
        b.net.outcomes
    );
    assert_eq!(server_block(b, at), "base:sea_grass");
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(grass));
}

fn place_pair_while_flying(strafe: f32) -> [f64; 2] {
    let mut w = world(7);
    let b = &mut w.bench;
    enter_creative(b);
    take_from_palette(b, "stone");

    let origin = b.at(0, 0, 0);
    let base = feet(b);
    b.net.enable_virtual_clock();
    b.beats(1).unwrap();
    b.game.allow_flight(true);
    assert!(b.game.set_flying(true));
    for _ in 0..8 {
        let mut climb = FrameInput::default();
        climb.movement.jump = true;
        b.frame(climb);
        b.net.tick().unwrap();
    }
    b.beats(5).unwrap();
    assert!(b.game.flying());
    assert!(b.game.player().body.pos.y > base.y as f64 + 2.0);
    b.aim([
        (base.x - origin.x) as f32 + 0.5,
        0.0,
        (base.z - origin.z) as f32 + 0.5,
    ]);
    b.net.outcomes.clear();

    let cells = [base, base.offset([0, 1, 0])];
    let stone = b.block_id("base:stone");
    // 第二次点击用到第一次显示的方块，两个请求都发出后才收回话。
    let mut click = place();
    click.movement.right = strafe;
    let mut distances = [0.0; 2];
    for (at, distance) in cells.into_iter().zip(&mut distances) {
        let before = b.game.player().body.pos;
        let out = frame_and_send(b, &click);
        let delta = b.game.player().body.pos - before;
        *distance = delta.x.hypot(delta.z);
        assert!(b.game.flying());
        assert_eq!(out.placed, Some(at));
        assert_eq!(b.game.block(at), Some(stone));
    }
    b.settle().unwrap();
    assert_placed(b, &cells, "base:stone");
    distances
}

#[test]
fn two_quick_clicks_while_flying_place_both_blocks() {
    assert_eq!(place_pair_while_flying(0.0), [0.0; 2]);
}

#[test]
fn placing_while_moving_in_flight_reaches_authority() {
    let distances = place_pair_while_flying(0.25);
    assert!(
        distances.into_iter().all(|meters| meters > 0.01),
        "{distances:?}"
    );
}

#[test]
fn two_quick_survival_clicks_place_stone_and_each_cost_one() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.hold("stone", 3).unwrap();
    assert_eq!(b.count("stone"), 3);
    b.aim([0.5, 0.0, -1.5]);
    b.net.outcomes.clear();

    let cells = [b.at(0, 0, -2), b.at(0, 0, 2)];
    let stone = b.block_id("base:stone");
    let mut turn_and_click = place();
    turn_and_click.mouse_delta.x = std::f32::consts::PI / b.game.player().cfg.sensitivity;
    for (at, input) in cells.into_iter().zip([place(), turn_and_click]) {
        assert_eq!(frame_and_send(b, &input).placed, Some(at));
        assert_eq!(b.game.block(at), Some(stone));
    }
    b.settle().unwrap();
    assert_placed(b, &cells, "base:stone");
    b.until("两次放置共扣两块石头", |b| b.count("stone") == 1)
        .unwrap();
}

fn palette_click(b: &mut Stepper, key: &str) -> RemoteCmd {
    let (items, recipes) = b.game.shared_catalog();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut screen = CreativeScreen::new((1280.0, 720.0), &items);
    let click = |screen: &mut CreativeScreen, inv: &mut mw_items::PlayerInv, rect: Rect, shift| {
        for event in [
            UiEvent::Move {
                x: rect.x + 4.0,
                y: rect.y + 4.0,
            },
            UiEvent::Press {
                button: Button::Left,
                shift,
            },
            UiEvent::Release {
                button: Button::Left,
            },
        ] {
            screen.event(&event, &data, inv);
        }
    };
    let search = screen.search_box();
    click(&mut screen, &mut b.inv, search, false);
    for c in key.chars() {
        screen.event(&UiEvent::Char(c), &data, &mut b.inv);
    }
    let item = items.id(key).unwrap();
    let index = screen.shown().iter().position(|&id| id == item).unwrap();
    let result = screen.result_cell(index).unwrap();
    click(&mut screen, &mut b.inv, result, true);
    screen.event(&UiEvent::Key(Key::Inventory), &data, &mut b.inv);

    assert_eq!(b.inv.held().unwrap().item, item);
    let actions = translate_each(&screen.ops, Window::Inventory);
    assert_eq!(actions.len(), 1);
    let cmd = window_cmd(actions.into_iter().next().unwrap(), b.game.throw_aim()).unwrap();
    assert!(matches!(cmd, RemoteCmd::Palette { item: id, button: PALETTE_GIVE } if id == item.0));
    cmd
}

#[test]
fn placing_immediately_after_taking_from_creative_palette_uses_the_new_item() {
    let mut w = world(7);
    let b = &mut w.bench;
    enter_creative(b);
    b.aim([0.5, 0.0, -1.5]);
    assert!(b.inv.held().is_none());
    b.net.outcomes.clear();

    let at = b.at(0, 0, -2);
    let stone = b.block_id("base:stone");
    let inventories = b.net.inventories;
    let take = palette_click(b, "stone");
    let take = b.net.command(take).unwrap();
    // 界面预测已经更新主手，取物命令和右键之间不收取服务端回话。
    assert_eq!(frame_and_send(b, &place()).placed, Some(at));
    assert_eq!(b.game.block(at), Some(stone));
    assert!(b.net.pending.contains_key(&take));
    b.settle().unwrap();

    assert_eq!(b.net.outcomes.remove(&take), Some(Ok(())));
    assert_placed(b, &[at], "base:stone");
    let count = b.items.max_stack(b.items.id("stone").unwrap());
    b.until("收到创造背包", |b| {
        b.net.inventories > inventories && b.count("stone") == count
    })
    .unwrap();
}
