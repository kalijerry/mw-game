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
