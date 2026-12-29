//! 体素界面的窗口测试。

#[cfg(feature = "farm")]
mod basket;
#[cfg(feature = "factory")]
mod covers;
#[cfg(feature = "factory")]
mod enchant;
#[cfg(feature = "factory")]
mod frequency;
#[cfg(feature = "factory")]
mod open;
mod pause;
#[cfg(feature = "factory")]
mod site;
#[cfg(feature = "factory")]
mod sorter;
#[cfg(feature = "factory")]
mod tank;
use super::*;
#[cfg(feature = "factory")]
use mw_net_glue::Stepper;
#[cfg(feature = "factory")]
use mw_play::{LockWindow, MachineWindow, PipeWindow, QuickCmd, QuickReply, WindowState};
use mw_stream::StreamConfig;
#[cfg(feature = "factory")]
use mw_ui::TagChoice;
use mw_world::Coord;

/// 进程内服务开一个新世界：只给要看服务端落地结果的用例用。
#[cfg(feature = "factory")]
fn bench(dir: &std::path::Path) -> Stepper {
    mw_network::authority::create_world(dir, 2026).unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    Stepper::open(dir, cfg).unwrap()
}

/// 服务端此刻回给 `at` 那格管件的内容，原样给界面装。
#[cfg(feature = "factory")]
fn pipe_data(b: &mut Stepper, at: BlockPos) -> Vec<u8> {
    b.machine(at).unwrap().expect("那里应是管件")
}

/// 管件内容里的设置文本行。
#[cfg(feature = "factory")]
fn pipe_lines(data: &[u8]) -> Vec<String> {
    let (_, inner) = LockWindow::window(data).unwrap();
    PipeWindow::decode(inner).unwrap().lines
}

/// 把界面攒下的设置命令发给服务端，逐条确认执行了。
#[cfg(feature = "factory")]
fn send(b: &mut Stepper, vui: &mut VoxelUi) {
    for c in vui.take_machine_cmds() {
        let key = b.net.factory(c.pos, c.kind, &c.item, c.count);
        let key = key.expect("命令没有发出");
        b.settle().unwrap();
        assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())), "{}", c.item);
    }
}

fn escape_free() -> egui::RawInput {
    egui::RawInput::default()
}

fn sized(mut raw: egui::RawInput) -> egui::RawInput {
    raw.screen_rect = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(1280., 800.),
    ));
    raw
}

#[test]
fn preparing_assets_preserves_the_first_key_and_never_reloads_icons() {
    let mut game = crate::test_world::empty();
    let mut vui = VoxelUi::new(&game).unwrap();
    let ctx = egui::Context::default();
    vui.ui
        .push_events([mw_ui::UiEvent::Key(mw_ui::Key::Escape)]);
    vui.ui
        .prepare_assets(&ctx, || Err("没有方块图标，按物品图标回退".into()));
    let skin = vui.ui.skin().unwrap();
    assert!(!vui.ui.paused());
    assert!(vui.take_actions().is_empty());
    vui.ui.prepare_assets(&ctx, || panic!("同一局重复读包"));
    let _ = vui.run(&mut game, &ctx, sized(Default::default()), &|_| {});
    assert!(vui.ui.paused());
    assert_eq!(vui.ui.skin().unwrap().revision(), skin.revision());
}

#[cfg(feature = "factory")]
fn escape() -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    }
}

/// 机器没了时服务端不再回窗口内容，宿主据此关窗。
#[cfg(feature = "factory")]
#[test]
fn a_machine_window_closes_when_the_server_no_longer_has_the_machine() {
    let mut g = crate::test_world::standing();
    let mut vui = VoxelUi::new(&g).unwrap();
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    let win = MachineWindow {
        feed: mw_play::PowerFeed::Cable,
        rev: 1,
        state: WindowState::Idle,
        reason: 1,
        reason_item: String::new(),
        missing: Vec::new(),
        progress: (0, 0),
        energy: 0,
        inputs: Vec::new(),
        outputs: Vec::new(),
        generator: None,
        recipes: Vec::new(),
        choice: None,
        must_pick: false,
        valve: None,
        meter: None,
        outages: None,
        pumped: None,
        faces: 0,
        tanks: Vec::new(),
        page: Vec::new(),
        process: None,
    };
    let at = BlockPos::new(10, 1, 8);
    vui.adopt_remote_machine(&g, at, &win.encode(), true)
        .unwrap();
    assert!(vui.ui.machine_open());
    assert!(vui.take_actions().contains(&UiAction::Opened));
    vui.close_remote_machine();
    assert!(!vui.ui.machine_open());
    assert!(vui.take_actions().contains(&UiAction::Closed));
    assert_eq!(vui.open_machine_pos(), None);
}

/// 整张网络的打标在服务端做；客户端只发一条设置。
#[cfg(feature = "factory")]
#[test]
fn the_label_picker_sends_the_pick_to_the_server() {
    let mut g = crate::test_world::standing();
    let at = BlockPos::new(10, 1, 8);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_label(&g, at, 5);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Label(_)));
    let pick = TagChoice {
        tag: 5,
        name: "铁线".into(),
        icon: Some(2),
        color: None,
    };
    let note = vui.apply_tag(&mut g, pick);
    assert_eq!(
        note,
        mw_ui::i18n::tr_args("desk.vui.tag_sent", &[("tag", "5")])
    );
    // 打标设置的线上文本是 `label:标签:图标:颜色:名称`，设置类命令编号 6。
    let sent = QuickCmd {
        kind: 6,
        item: "label:5:2:-:铁线".into(),
        count: 1,
    };
    assert_eq!(
        g.remote_quick(at, None),
        QuickReply::Done {
            cmds: vec![sent],
            notes: Vec::new()
        }
    );
    assert_eq!(
        vui.apply_tag(&mut g, TagChoice::default()),
        "",
        "没有目标就不动"
    );
    assert_eq!(g.remote_quick(at, None), QuickReply::Open);
}

#[test]
fn a_chest_opens_in_a_window_and_closes_when_broken() {
    let mut g = crate::test_world::standing();
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as Coord + 2, feet.y as Coord, feet.z as Coord);
    crate::test_world::place_chest(&mut g, at);
    let mut vui = VoxelUi::new(&g).unwrap();
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    vui.open_chest(&mut g, at);
    assert!(vui.ui.machine_open());
    assert!(vui.take_actions().contains(&UiAction::Opened));
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(vui.ui.machine_open(), "窗口保持打开");
    g.set_block(at, mw_world::AIR);
    g.frame(&FrameInput::default(), 0.016);
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(!vui.ui.machine_open(), "箱子被拆，窗口关掉");
}
