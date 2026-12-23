//! 储罐页：收到服务端内容开页，画出整根连柱每个罐的液体与存量。

use super::*;
use mw_play::{TankCell, TankWindow};
use mw_world::Coord;

/// 竖着叠两个储罐。
fn two_tanks(g: &mut VoxelGame) -> BlockPos {
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as Coord + 2, feet.y as Coord, feet.z as Coord);
    let tank = g.registry().lookup("base:tank").unwrap();
    g.set_block(at, tank);
    g.set_block(at.offset([0, 1, 0]), tank);
    g.frame(&FrameInput::default(), 0.016);
    at
}

fn texts(vui: &VoxelUi, g: &VoxelGame) -> Vec<String> {
    let mut list = mw_ui::DrawList::default();
    let data = mw_ui::Data {
        items: g.items(),
        recipes: g.recipes(),
    };
    vui.ui.ui.draw(&data, vui.ui.player(), None, &mut list);
    list.cmds
        .iter()
        .filter_map(|c| match c {
            mw_ui::DrawCmd::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_server_column_opens_the_page_bottom_cell_filled() {
    let mut g = crate::test_world::standing();
    let at = two_tanks(&mut g);
    assert!(g.is_tank_at(at));
    assert!(!g.is_tank_at(at.offset([0, 5, 0])));
    // 服务端内容：下面那个罐装了 5000 毫升水，上面是空的。
    let cell = |fluid: Option<&str>, amount| TankCell {
        fluid: fluid.map(str::to_owned),
        amount,
        capacity: 12_000,
    };
    let win = TankWindow {
        rev: 1,
        at: 0,
        cells: vec![cell(Some("water"), 5_000), cell(None, 0)],
    };
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    vui.adopt_remote_machine(&g, at, &win.encode(), true)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Tank(_)));
    assert!(vui.take_actions().contains(&UiAction::Opened));
    let t = texts(&vui, &g);
    let total = mw_ui::i18n::tr_args("ui.tank.total", &[("amount", "5000"), ("cap", "24000")]);
    let empty = mw_ui::i18n::tr_args("ui.tank.row_empty", &[("cap", "12000")]);
    assert!(t.contains(&total), "{t:?}");
    assert!(t.contains(&empty), "上面那个罐是空的：{t:?}");
    assert!(
        t.iter().any(|s| s.contains("5000 / 12000")),
        "下面那个罐装了 5000 毫升：{t:?}"
    );
}

#[test]
fn online_the_server_content_opens_the_same_page_and_refresh_is_ignored() {
    let g = crate::test_world::standing();
    let at = BlockPos::new(3, 9, 3);
    let win = TankWindow {
        rev: 2,
        at: 0,
        cells: vec![
            TankCell {
                fluid: Some("water".into()),
                amount: 7_000,
                capacity: 12_000,
            },
            TankCell {
                fluid: None,
                amount: 0,
                capacity: 12_000,
            },
        ],
    };
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    // 窗口外的刷新（open 为假）不开页。
    vui.adopt_remote_machine(&g, at, &win.encode(), false)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Hud));
    vui.adopt_remote_machine(&g, at, &win.encode(), true)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Tank(_)));
    let t = texts(&vui, &g);
    let total = mw_ui::i18n::tr_args("ui.tank.total", &[("amount", "7000"), ("cap", "24000")]);
    assert!(t.contains(&total), "{t:?}");
    // 损坏的字节回错误说明，不开页。
    let mut bad = win.encode();
    bad.pop();
    let mut other = VoxelUi::new(&g).unwrap();
    assert!(other.adopt_remote_machine(&g, at, &bad, true).is_err());
}
