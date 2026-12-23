//! 面件与直插方块窗口：应用时发给服务端的设置，和装进服务端现值后画出的表单。
//!
//! 面件扣料、退料与运转的规则由服务端和工厂域的测试核对。

use super::*;
use mw_play::sorter_api::cover::CoverTarget;
use mw_ui::{FormChoice, FormValue};
use mw_world::Coord;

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
fn open_face(vui: &mut VoxelUi, g: &mut VoxelGame, target: &CoverTarget, data: Option<&[u8]>) {
    vui.open_cover(g, target.clone());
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
    let (mut g, mut vui, at) = hosted("base:crusher");
    let target = CoverTarget {
        pos: at,
        face: 2,
        item: "cover_push_t1".into(),
    };
    open_face(&mut vui, &mut g, &target, None);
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
    let note = vui.apply_form(&mut g, choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    assert_eq!(sent(&mut vui, at), ["cover:2:push:pull:1:coal"]);
    open_face(&mut vui, &mut g, &target, None);
    vui.apply_form(&mut g, apply(true, Vec::new()));
    assert_eq!(sent(&mut vui, at), ["cover:2:off"]);
}

#[test]
fn a_meter_needs_an_item_and_online_apply_becomes_a_command() {
    let (mut g, mut vui, at) = hosted("base:crusher");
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
    vui.open_cover(&mut g, target.clone());
    // 联机先查现值：回来之前不开窗。
    assert!(!matches!(vui.ui.ui.screen, mw_ui::Screen::Form(_)));
    assert_eq!(vui.take_cover_query(), Some(at));
    assert_eq!(vui.take_cover_query(), None);
    assert_eq!(vui.cover_arrived(at, None), Ok(true));
    let note = vui.apply_form(&mut g, apply(false, values(Vec::new())));
    assert_eq!(note, mw_ui::i18n::tr("ui.cover.need_item"));
    assert!(vui.take_machine_cmds().is_empty());
    vui.open_cover(&mut g, target);
    assert_eq!(vui.take_cover_query(), Some(at));
    assert_eq!(vui.cover_arrived(at, None), Ok(true));
    vui.apply_form(&mut g, apply(false, values(vec![coal])));
    let cmds = vui.take_machine_cmds();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].item, "cover:0:meter:push:keep:8:coal");
    assert_eq!((cmds[0].kind, cmds[0].pos), (6, [at.x, at.y, at.z]));
}

#[test]
fn inline_blocks_open_their_own_window_and_keep_the_setting() {
    let (mut g, mut vui, at) = hosted("base:inline_regulator");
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
    let note = vui.apply_form(&mut g, choice);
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
    let (mut g, mut vui, at) = hosted("base:crusher");
    vui.open_cover(
        &mut g,
        CoverTarget {
            pos: at,
            face: 2,
            item: "cover_switch".into(),
        },
    );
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
fn the_inline_filter_takes_rule_cards_like_a_filter_pipe() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    let at = b.at(2, 0, 0);
    b.set([2, 0, 0], "base:inline_filter").unwrap();
    b.beats(5).unwrap();
    let mut vui = VoxelUi::new(&b.game).unwrap();
    vui.local.online = true;
    let data = pipe_data(&mut b, at);
    vui.adopt_remote_machine(&b.game, at, &data, true).unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let rule = "white;all;name=锭".to_owned();
    let choice = mw_ui::ListChoice {
        rows: vec![Vec::new()],
        rules: vec![Some(rule.clone())],
        code: None,
    };
    vui.apply_lists(&mut b.game, choice);
    send(&mut b, &mut vui);
    let data = pipe_data(&mut b, at);
    assert_eq!(
        pipe_lines(&data),
        ["inline:allow:".to_owned(), format!("rule:in:{rule}")]
    );
    // 手选名单盖掉规则。
    vui.adopt_remote_machine(&b.game, at, &data, true).unwrap();
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = mw_ui::ListChoice {
        rows: vec![vec![coal]],
        rules: vec![None],
        code: None,
    };
    vui.apply_lists(&mut b.game, choice);
    send(&mut b, &mut vui);
    assert_eq!(pipe_lines(&pipe_data(&mut b, at)), ["inline:allow:coal"]);
}

#[test]
fn a_push_cover_can_filter_by_rule_cards() {
    let (mut g, mut vui, at) = hosted("base:crusher");
    let target = CoverTarget {
        pos: at,
        face: 2,
        item: "cover_push_t1".into(),
    };
    open_face(&mut vui, &mut g, &target, None);
    let form = vec![
        FormValue::Choice(0),
        FormValue::Choice(1),
        FormValue::Items(Vec::new()),
    ];
    vui.apply_form(&mut g, apply(false, form));
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let rule = "white;all;name=锭".to_owned();
    let choice = mw_ui::ListChoice {
        rows: vec![Vec::new()],
        rules: vec![Some(rule.clone())],
        code: None,
    };
    vui.apply_lists(&mut g, choice);
    let want = format!("cover:2:push:push:1:rule={rule}");
    assert_eq!(sent(&mut vui, at), std::slice::from_ref(&want));
    // 再打开时表单记得是按规则筛的。
    open_face(&mut vui, &mut g, &target, Some(&cover_reply(&want)));
    let mw_ui::Screen::Form(form) = &vui.ui.ui.screen else {
        panic!("没有开窗");
    };
    assert!(matches!(
        form.fields()[1],
        mw_ui::FormField::Choice { at: 1, .. }
    ));
}

/// 联机的准星信息还不给读数件这一行（只读本机工厂），这一项暂留旧单机局。
#[test]
fn a_readout_cover_shows_the_count_where_the_player_looks() {
    let mut g = game();
    let at = place(&mut g, "base:chest");
    let coal = g.items().id("coal").unwrap();
    let chest = g.chest_at(at).unwrap();
    chest
        .write()
        .unwrap()
        .give(mw_play::ChestStack::new(coal, 40));
    let mut vui = VoxelUi::new(&g).unwrap();
    let hit = mw_player::Hit {
        cell: mw_player::CellVec::new(at.x, at.y, at.z),
        normal: mw_player::CellVec::Y,
        distance: 1.0,
    };
    let shows = |g: &mut VoxelGame| {
        let info = g.look_info(Some(hit), false).unwrap();
        info.lines.iter().any(|l| l.starts_with("读数：40 / "))
    };
    assert!(!shows(&mut g));
    vui.ui.give("cover_readout", 1).unwrap();
    vui.open_cover(
        &mut g,
        CoverTarget {
            pos: at,
            face: 2,
            item: "cover_readout".into(),
        },
    );
    vui.apply_form(&mut g, apply(false, Vec::new()));
    assert!(shows(&mut g));
}
