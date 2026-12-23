//! 合成终端的合成区：网络里的料没了，点成品不再发制作命令。
//! 有料时的预览与命令见 `voxel_vault/online/tests.rs`；
//! 服务端扣料、给成品见 `client/glue/tests/hosted/logistics/vault_craft.rs`。

use crate::voxel_ui::VoxelUi;
use mw_net::{RemoteLine, TerminalView, VaultOp};
use mw_play::VoxelGame;
use mw_ui::{Button, Rect, Screen, UiEvent};
use mw_world::BlockPos;

fn page(vui: &mut VoxelUi) -> &mut mw_ui::VaultScreen {
    match &mut vui.ui.ui.screen {
        Screen::Vault(s) => s,
        _ => panic!("终端页没开"),
    }
}

/// 在页面上点一下，页面交出的动作照游戏里那样转给终端。
fn click(vui: &mut VoxelUi, g: &mut VoxelGame, at: Rect, button: Button) {
    let (x, y) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
    let mut bag = mw_items::PlayerInv::new();
    page(vui).event(&UiEvent::Move { x, y }, g.items(), &mut bag);
    let press = UiEvent::Press {
        button,
        shift: false,
    };
    for action in page(vui).event(&press, g.items(), &mut bag) {
        vui.vault_action(g, &action);
    }
}

fn stock(lines: &[(&str, u64)]) -> TerminalView {
    let line = |&(key, count): &(&str, u64)| RemoteLine {
        key: key.into(),
        fluid: false,
        count,
        craftable: false,
    };
    TerminalView {
        lines: lines.iter().map(line).collect(),
        ..TerminalView::default()
    }
}

#[test]
fn the_crafting_grid_stops_sending_once_the_network_runs_out() {
    let mut g = crate::test_world::standing();
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos), &mut Vec::new());
    vui.adopt_remote_vault(&g, pos, Some(stock(&[("log", 1)])), true);
    // 中键选网络里的原木，左键放进中间的合成格，再点成品。
    let row = page(&mut vui).cell_rect(0);
    click(&mut vui, &mut g, row, Button::Middle);
    let cell = page(&mut vui).craft_cell_rect(4);
    click(&mut vui, &mut g, cell, Button::Left);
    let result = page(&mut vui).result_rect();
    click(&mut vui, &mut g, result, Button::Left);
    let mut pattern: [Option<String>; 9] = Default::default();
    pattern[4] = Some("log".into());
    let op = VaultOp::Craft {
        pattern: Box::new(pattern),
        all: false,
    };
    assert_eq!(vui.take_vault_ops(), vec![([1, 2, 3], op)]);
    // 服务端刷新：原木用完了。
    vui.adopt_remote_vault(&g, pos, Some(stock(&[])), false);
    let result = page(&mut vui).result_rect();
    click(&mut vui, &mut g, result, Button::Left);
    assert!(vui.take_vault_ops().is_empty(), "料没了不发制作");
}
