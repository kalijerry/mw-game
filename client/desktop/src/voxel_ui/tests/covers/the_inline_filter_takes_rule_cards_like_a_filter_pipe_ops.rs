//! 从 `covers` 拆出：`the_inline_filter_takes_rule_cards_like_a_filter_pipe`、`a_push_cover_can_filter_by_rule_cards`、`a_readout_cover_shows_the_count_where_the_player_looks`。

use super::*;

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

#[test]
fn a_readout_cover_shows_the_count_where_the_player_looks() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    let at = b.at(2, 0, 0);
    b.set([2, 0, 0], "base:chest").unwrap();
    b.hold("coal", 40).unwrap();
    let coal = b.items.id("coal").unwrap();
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == coal))
        .unwrap();
    let window = mw_net_glue::Window::Container([at.x, at.y, at.z]);
    let quick = mw_ui::slot_ops::SlotOp {
        region: mw_ui::slots::Region::Player,
        kind: mw_ui::slot_ops::KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 40,
    };
    b.slots(window, &[quick]).unwrap();
    b.until("放进箱子", |b| b.count("coal") == 0).unwrap();
    let hit = mw_player::Hit {
        cell: mw_player::CellVec::new(at.x, at.y, at.z),
        normal: mw_player::CellVec::Y,
        distance: 1.0,
    };
    // 桌面端每帧按准星问服务端；台架没有界面层，这里问回来装给游戏。
    let shows = |b: &mut Stepper| {
        let chest = b.chest(at).unwrap().expect("那里应是箱子");
        b.game.install_looked_box(at, &chest);
        let data = b.machine(at).unwrap();
        b.game.install_looked_machine(at, data.as_deref());
        let info = b.game.look_info(Some(hit), false).unwrap();
        info.lines.iter().any(|l| l.starts_with("读数：40 / "))
    };
    assert!(!shows(&mut b));
    b.hold("cover_readout", 1).unwrap();
    let mut vui = VoxelUi::new(&b.game).unwrap();
    vui.local.online = true;
    vui.ui.give("cover_readout", 1).unwrap();
    vui.open_cover(
        &mut b.game,
        CoverTarget {
            pos: at,
            face: 2,
            item: "cover_readout".into(),
        },
    );
    let data = b.machine(at).unwrap();
    assert_eq!(vui.take_cover_query(), Some(at));
    assert!(vui.cover_arrived(at, data.as_deref()).unwrap());
    vui.apply_form(&mut b.game, apply(false, Vec::new()));
    send(&mut b, &mut vui);
    assert!(shows(&mut b));
}
