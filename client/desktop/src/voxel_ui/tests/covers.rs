//! 面件与直插方块窗口：应用时发给服务端的设置，和装进服务端现值后画出的表单。
//!
//! 面件扣料、退料与运转的规则由服务端和工厂域的测试核对。

use super::*;
use mw_play::sorter_api::cover::CoverTarget;
use mw_ui::{FormChoice, FormValue};
use mw_world::Coord;
mod the_inline_filter_takes_rule_cards_like_a_filter_pipe_ops;

/// 玩家旁边放一个方块。
fn place(g: &mut VoxelGame, name: &str) -> BlockPos {
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as Coord + 2, feet.y as Coord, feet.z as Coord);
    let id = g.registry().lookup(name).unwrap();
    g.set_block(at, id);
    g.frame(&FrameInput::default(), 0.016);
    at
}

fn apply(remove: bool, values: Vec<FormValue>) -> FormChoice {
    FormChoice { remove, values }
}

/// 脚边放好宿主方块的联机局。
fn hosted(name: &str) -> (VoxelGame, VoxelUi, BlockPos) {
    let mut g = crate::test_world::standing();
    let at = place(&mut g, name);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    (g, vui, at)
}

/// 右键面件并装进服务端现值：`data` 为空表示这一格还什么都没设。
fn open_face(vui: &mut VoxelUi, target: &CoverTarget, data: Option<&[u8]>) {
    vui.open_cover(target.clone());
    assert_eq!(vui.take_cover_query(), Some(target.pos));
    assert_eq!(vui.cover_arrived(target.pos, data), Ok(true));
}

/// 按线格式手写一份只有一行面件设置的服务端回复。
fn cover_reply(line: &str) -> Vec<u8> {
    let mut head = vec![b'P'];
    head.extend(1u64.to_le_bytes());
    head.extend(1u16.to_le_bytes());
    head.extend((line.len() as u16).to_le_bytes());
    head.extend(line.as_bytes());
    let mut data = b"\xffCVR".to_vec();
    data.extend((head.len() as u32).to_le_bytes());
    data.extend(head);
    data
}

/// 界面发出的设置命令：都打在 `at` 上，件数为一，返回各条文本。
fn sent(vui: &mut VoxelUi, at: BlockPos) -> Vec<String> {
    let cmds = vui.take_machine_cmds();
    assert!(cmds
        .iter()
        .all(|c| (c.kind, c.pos, c.count) == (6, [at.x, at.y, at.z], 1)));
    cmds.into_iter().map(|c| c.item).collect()
}

#[test]
fn the_push_cover_window_sends_its_face_and_can_take_it_off() {
    let (_, mut vui, at) = hosted("base:crusher");
    let target = CoverTarget {
        pos: at,
        face: 2,
        item: "cover_push_t1".into(),
    };
    open_face(&mut vui, &target, None);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Form(_)));
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = apply(
        false,
        vec![
            FormValue::Choice(1),
            FormValue::Choice(0),
            FormValue::Items(vec![coal]),
        ],
    );
    let note = vui.apply_form(choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    assert_eq!(sent(&mut vui, at), ["cover:2:push:pull:1:coal"]);
    open_face(&mut vui, &target, None);
    vui.apply_form(apply(true, Vec::new()));
    assert_eq!(sent(&mut vui, at), ["cover:2:off"]);
}

#[test]
fn a_meter_needs_an_item_and_online_apply_becomes_a_command() {
    let (_, mut vui, at) = hosted("base:crusher");
    let target = CoverTarget {
        pos: at,
        face: 0,
        item: "cover_meter".into(),
    };
    let coal = vui.ui.items().id("coal").unwrap();
    let values = |items| {
        vec![
            FormValue::Choice(0),
            FormValue::Choice(2),
            FormValue::Number(8),
            FormValue::Items(items),
        ]
    };
    vui.open_cover(target.clone());
    // 联机先查现值：回来之前不开窗。
    assert!(!matches!(vui.ui.ui.screen, mw_ui::Screen::Form(_)));
    assert_eq!(vui.take_cover_query(), Some(at));
    assert_eq!(vui.take_cover_query(), None);
    assert_eq!(vui.cover_arrived(at, None), Ok(true));
    let note = vui.apply_form(apply(false, values(Vec::new())));
    assert_eq!(note, mw_ui::i18n::tr("ui.cover.need_item"));
    assert!(vui.take_machine_cmds().is_empty());
    vui.open_cover(target);
    assert_eq!(vui.take_cover_query(), Some(at));
    assert_eq!(vui.cover_arrived(at, None), Ok(true));
    vui.apply_form(apply(false, values(vec![coal])));
    let cmds = vui.take_machine_cmds();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].item, "cover:0:meter:push:keep:8:coal");
    assert_eq!((cmds[0].kind, cmds[0].pos), (6, [at.x, at.y, at.z]));
}

#[test]
fn inline_blocks_open_their_own_window_and_keep_the_setting() {
    let (g, mut vui, at) = hosted("base:inline_regulator");
    assert_eq!(g.inline_device(at), Some("base:inline_regulator"));
    let reply = |lines: &[&str]| {
        let lines = lines.iter().map(|l| (*l).to_owned()).collect();
        PipeWindow { rev: 1, lines }.encode()
    };
    vui.adopt_remote_machine(&g, at, &reply(&[]), true).unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Form(_)));
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = apply(
        false,
        vec![FormValue::Items(vec![coal]), FormValue::Number(5)],
    );
    let note = vui.apply_form(choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    let want = ["inline:allow:coal", "inline:count:coal:5"];
    assert_eq!(sent(&mut vui, at), want);
    // 服务端回现值，再开窗能读回。
    vui.adopt_remote_machine(&g, at, &reply(&want), true)
        .unwrap();
    let mw_ui::Screen::Form(form) = &vui.ui.ui.screen else {
        panic!("没有开窗");
    };
    assert!(matches!(
        form.fields(),
        [
            mw_ui::FormField::Items { items, .. },
            mw_ui::FormField::Number { value: 5, .. }
        ] if items == &[coal]
    ));
}

#[test]
fn online_the_window_shows_what_the_server_has_set() {
    let (_, mut vui, at) = hosted("base:crusher");
    vui.open_cover(CoverTarget {
        pos: at,
        face: 2,
        item: "cover_switch".into(),
    });
    assert_eq!(vui.take_cover_query(), Some(at));
    // 服务端回复按线格式手写：别人把这一面设成了 9。
    let data = cover_reply("cover:2:switch:9");
    assert_eq!(vui.cover_arrived(at, Some(&data)), Ok(true));
    let mw_ui::Screen::Form(form) = &vui.ui.ui.screen else {
        panic!("没有开窗");
    };
    assert!(matches!(
        form.fields(),
        [mw_ui::FormField::Number { value: 9, .. }]
    ));
}

#[test]
fn a_pump_cover_can_reach_the_fourth_tank_and_beyond() {
    let (_, mut vui, at) = hosted("base:crusher");
    let target = CoverTarget {
        pos: at,
        face: 2,
        item: "cover_pump_t1".into(),
    };
    open_face(&mut vui, &target, None);
    let mw_ui::Screen::Form(form) = &vui.ui.ui.screen else {
        panic!("没有开表单");
    };
    let limit = form.fields().iter().find_map(|f| match f {
        mw_ui::FormField::Number { min, max, .. } => Some((*min, *max)),
        _ => None,
    });
    assert_eq!(limit, Some((1, 8)));
    let note = vui.apply_form(apply(
        false,
        vec![FormValue::Choice(1), FormValue::Number(4)],
    ));
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    let commands = sent(&mut vui, at);
    assert!(commands[0].ends_with(":4"), "{commands:?}");
}
