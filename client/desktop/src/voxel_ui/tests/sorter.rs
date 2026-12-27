//! 分拣管名单窗口：右键的出口数、应用时发给服务端的名单、装进服务端现值后能读回。

use super::*;
use mw_ui::ListChoice;
use mw_world::Coord;

/// 一格分拣管，三面接管：入口加两个出口。
fn t_junction(g: &mut VoxelGame) -> BlockPos {
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as Coord + 2, feet.y as Coord, feet.z as Coord);
    let pipe = g.registry().lookup("base:pipe_t0").unwrap();
    let sorter = g.registry().lookup("base:pipe_sorter").unwrap();
    g.set_block(at, sorter);
    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1]] {
        g.set_block(at.offset(d), pipe);
    }
    g.frame(&FrameInput::default(), 0.016);
    at
}

#[test]
fn the_sorter_window_sends_lists_for_the_cell_and_reads_them_back() {
    let mut g = crate::test_world::standing();
    let at = t_junction(&mut g);
    assert_eq!(g.sorter_exits(at), 2, "三面接管，减去入口剩两个出口");
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    let reply = |lines: &[&str]| {
        let lines = lines.iter().map(|l| (*l).to_owned()).collect();
        mw_play::PipeWindow { rev: 1, lines }.encode()
    };
    vui.adopt_remote_machine(&g, at, &reply(&["filter:"]), true)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    assert!(vui.take_actions().contains(&UiAction::Opened));
    let coal = vui.ui.items().id("coal").unwrap();
    let stick = vui.ui.items().id("stick").unwrap();
    // 第一行入口过滤，之后两个出口。
    let choice = ListChoice {
        code: None,
        rules: Vec::new(),
        rows: vec![vec![coal], vec![], vec![coal, stick]],
    };
    let note = vui.apply_lists(&mut g, choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    let specs: Vec<_> = vui
        .take_machine_cmds()
        .into_iter()
        .map(|c| c.item)
        .collect();
    assert_eq!(specs, ["filter:coal", "list:0:", "list:1:coal,stick"]);
    // 再打开：现有设置回到各行里，名单页画出三个已选物品加两个候选。
    let now = reply(&["filter:coal", "list:1:coal,stick"]);
    vui.adopt_remote_machine(&g, at, &now, true).unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let mut list = mw_ui::DrawList::default();
    let data = mw_ui::Data {
        items: g.items(),
        recipes: g.recipes(),
    };
    vui.ui.ui.draw(&data, vui.ui.player(), None, &mut list);
    let icons = list
        .cmds
        .iter()
        .filter(|c| matches!(c, mw_ui::DrawCmd::Item { .. }))
        .count();
    assert_eq!(icons, 3 + 2);
}

#[test]
fn online_the_server_content_opens_the_list_page_and_apply_becomes_commands() {
    let mut g = crate::test_world::standing();
    let at = t_junction(&mut g);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    let win = mw_play::PipeWindow {
        rev: 4,
        lines: vec!["filter:coal".into(), "list:0:stick".into()],
    };
    vui.adopt_remote_machine(&g, at, &win.encode(), true)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = ListChoice {
        code: None,
        rules: Vec::new(),
        rows: vec![vec![coal], vec![], vec![coal]],
    };
    let note = vui.apply_lists(&mut g, choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    let cmds = vui.take_machine_cmds();
    let specs: Vec<_> = cmds.iter().map(|c| (c.kind, c.item.as_str())).collect();
    assert_eq!(
        specs,
        vec![(6, "filter:coal"), (6, "list:0:"), (6, "list:1:coal")]
    );
    assert!(cmds
        .iter()
        .all(|c| c.pos == [at.x, at.y, at.z] && c.count == 1));
}

#[test]
fn the_filter_pipe_window_has_one_row_and_takes_nine_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    let at = b.at(2, 0, 0);
    b.set([2, 0, 0], "base:pipe_filter").unwrap();
    b.beats(5).unwrap();
    assert!(b.game.is_filter_pipe(at));
    let mut vui = VoxelUi::new(&b.game).unwrap();
    vui.local.online = true;
    let data = pipe_data(&mut b, at);
    vui.adopt_remote_machine(&b.game, at, &data, true).unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let names = [
        "coal",
        "stick",
        "iron_dust",
        "copper_dust",
        "iron_ingot",
        "copper_ingot",
        "gear",
        "iron_plate",
        "wire",
    ];
    let ids: Vec<_> = names.iter().filter_map(|n| vui.ui.items().id(n)).collect();
    assert_eq!(ids.len(), 9, "九种物品都在物品表里");
    let note = vui.apply_lists(
        &mut b.game,
        ListChoice {
            rows: vec![ids],
            rules: vec![None],
            code: None,
        },
    );
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    send(&mut b, &mut vui);
    let line = pipe_lines(&pipe_data(&mut b, at)).remove(0);
    assert_eq!(line.matches(',').count(), 8, "九项都写进去了：{line}");
}

#[test]
fn handheld_order_opens_from_inventory_and_sends_only_one_command_to_the_bound_desk() {
    use mw_ui::{Key, UiEvent};
    let g = crate::test_world::standing();
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    // 绑定的调度台位置，按当前坐标宽度写。
    let mut desk = Vec::new();
    mw_world::put_pos(&mut desk, mw_world::BlockPos::new(12, 65, -1));
    let items = vui.ui.items();
    let blank = mw_items::ItemStack::new(items.id("route_remote_orderer").unwrap(), 1);
    let bound = items.with_entry(blank, "route.desk", Some(desk));
    vui.ui.player_mut().inv.set(0, Some(blank));
    let mut notices = vec![];
    vui.open_orderer(&g, &mut notices);
    assert_eq!(notices.len(), 1);
    vui.ui.player_mut().inv.set(0, Some(bound));
    vui.open_orderer(&g, &mut notices);
    assert!(vui.take_machine_request().is_none());
    assert!(vui.ui.typing());
    let mw_ui::Screen::Route(s) = &mut vui.ui.ui.screen else {
        panic!("没有打开手持请求器")
    };
    for c in "coal".chars() {
        s.event(&UiEvent::Char(c));
    }
    let mut result = s.event(&UiEvent::Key(Key::Enter));
    let UiAction::ApplyRoute(choice) = result.remove(0) else {
        panic!("没有下单")
    };
    vui.apply_route(choice);
    let cmds = vui.take_machine_cmds();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].kind, 6);
    assert_eq!(cmds[0].pos, [12, 65, -1]);
    assert_eq!(cmds[0].item, "remote:order:coal:1");
    assert_eq!(cmds[0].count, 1);
}

#[test]
fn a_rule_row_is_written_as_a_rule_and_comes_back_on_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    // 一格分拣管，三面接管。
    b.set([0, 0, 2], "base:pipe_sorter").unwrap();
    for rel in [[1, 0, 2], [-1, 0, 2], [0, 0, 3]] {
        b.set(rel, "base:pipe_t0").unwrap();
    }
    b.beats(5).unwrap();
    let at = b.at(0, 0, 2);
    let mut vui = VoxelUi::new(&b.game).unwrap();
    vui.local.online = true;
    let data = pipe_data(&mut b, at);
    vui.adopt_remote_machine(&b.game, at, &data, true).unwrap();
    let choice = ListChoice {
        rows: vec![vec![], vec![], vec![]],
        rules: vec![None, Some("white;all;food".into()), None],
        code: None,
    };
    vui.apply_lists(&mut b.game, choice);
    send(&mut b, &mut vui);
    let data = pipe_data(&mut b, at);
    let config = pipe_lines(&data);
    assert!(
        config.contains(&"rule:0:white;all;food".to_owned()),
        "{config:?}"
    );

    // 重开后这一行显示成规则摘要。
    vui.adopt_remote_machine(&b.game, at, &data, true).unwrap();
    let mut list = mw_ui::DrawList::default();
    let data = mw_ui::Data {
        items: b.game.items(),
        recipes: b.game.recipes(),
    };
    vui.ui.ui.draw(&data, vui.ui.player(), None, &mut list);
    let white = mw_ui::i18n::tr("ui.rule.white");
    assert!(list.texts().any(|t| t.starts_with(&white)));
}

mod preflight;
