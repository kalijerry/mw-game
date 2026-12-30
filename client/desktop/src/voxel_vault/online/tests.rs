//! 联机终端页：服务端内容到了才开窗，页面动作只发命令。

use super::*;
use mw_net::{GearOp, RemoteDisk, RemoteLine, RemotePage, RemotePlan, RemoteProvider};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::{Button, Rect, Screen, UiEvent};
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

/// 联机页面测试不需要世界：开一个不装任何区块的联机局，只用物品表和方块表。
struct NoChunks;

impl ChunkSource for NoChunks {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!("不装区块")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_remote(
        &Default::default(),
        Arc::new(NoChunks),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap()
}

#[test]
fn online_terminal_opens_on_reply_and_takes_by_command() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos), &mut Vec::new());
    assert_eq!(vui.take_vault_request(), Some(pos));
    assert_eq!(vui.online_vault_pos(), None, "内容没到，页面不开");
    let view = TerminalView {
        lines: vec![RemoteLine {
            key: "plank".into(),
            fluid: false,
            count: 8,
            craftable: false,
        }],
        ..TerminalView::default()
    };
    vui.adopt_remote_vault(&g, pos, Some(view), true);
    assert_eq!(vui.online_vault_pos(), Some(pos));
    let key = g.items().id("plank").unwrap().0;
    let take = UiAction::VaultTake {
        fluid: false,
        key,
        amount: 5,
    };
    assert!(vui.online_vault_action(&g, &take));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::Take {
                item: "plank".into(),
                qty: 5
            }
        )]
    );
    vui.adopt_remote_vault(&g, pos, None, false);
    assert_eq!(vui.online_vault_pos(), None, "终端没了就关页");
}

#[test]
fn online_order_plans_then_starts_by_command() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos), &mut Vec::new());
    vui.adopt_remote_vault(&g, pos, Some(TerminalView::default()), true);
    let item = g.items().id("plank").unwrap().0;
    assert!(vui.online_vault_action(&g, &UiAction::OrderOpen { item }));
    assert_eq!(vui.online_vault_pos(), Some(pos), "下单窗口里仍在刷新");
    assert!(vui.online_vault_action(&g, &UiAction::OrderPlan { item, qty: 1 }));
    assert!(vui.take_vault_refresh());
    let ask = vui.online_plan_ask().unwrap();
    let view = TerminalView {
        plan: Some(RemotePlan {
            forming_wait: None,
            ask: ask.clone(),
            rows: Vec::new(),
            ready: true,
        }),
        ..TerminalView::default()
    };
    vui.adopt_remote_vault(&g, pos, Some(view), false);
    assert_eq!(vui.online_plan_ask(), None);
    let page = vui.ui.ui.order_screen().unwrap().page().clone();
    assert!(matches!(page, mw_ui::OrderPage::Plan { ready: true, .. }));
    vui.online_vault_action(&g, &UiAction::OrderStart { item, qty: 1 });
    vui.online_vault_action(&g, &UiAction::OrderKeep { item, qty: 1 });
    vui.online_vault_action(&g, &UiAction::OrderCancel { id: 9 });
    let name = String::from("plank");
    let ops: Vec<VaultOp> = vui.take_vault_ops().into_iter().map(|o| o.1).collect();
    assert_eq!(
        ops,
        vec![
            VaultOp::OrderStart {
                item: name.clone(),
                qty: 1
            },
            VaultOp::Keep {
                item: name,
                target: 1
            },
            VaultOp::OrderCancel { id: 9 },
        ]
    );
}

#[test]
fn online_drive_and_provider_windows_send_gear_commands() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    let view = |page| TerminalView {
        page: Some(page),
        ..TerminalView::default()
    };
    let disk = RemoteDisk {
        priority: 0,
        partition: None,
        item: "vault_disk_1".into(),
        used: 8,
        cap: 6000,
        fluid: false,
    };
    let rack = RemotePage::Drive(vec![Some(disk), None]);
    vui.adopt_remote_vault(&g, pos, Some(view(rack)), true);
    assert!(matches!(vui.ui.ui.screen, Screen::Drive(_)));
    assert!(vui.online_vault_action(&g, &UiAction::DriveEject { slot: 0 }));
    let group = RemoteProvider {
        pos: [4, 5, 6],
        block: "base:vault_assembler".into(),
        cards: vec![None; 2],
    };
    let feed = RemotePage::Providers(vec![group]);
    vui.adopt_remote_vault(&g, pos, Some(view(feed)), true);
    assert!(matches!(vui.ui.ui.screen, Screen::Providers(_)));
    vui.online_vault_action(&g, &UiAction::PatternTake { group: 0, slot: 1 });
    let ops: Vec<VaultOp> = vui.take_vault_ops().into_iter().map(|o| o.1).collect();
    assert_eq!(
        ops,
        vec![
            VaultOp::Gear(GearOp::RackEject { bay: 0 }),
            VaultOp::Gear(GearOp::CardEject {
                provider: [4, 5, 6],
                card: 1
            }),
        ]
    );
}

#[test]
fn online_terminal_takes_fluid_by_command_when_holding_empty_bucket() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos), &mut Vec::new());
    let view = TerminalView {
        lines: vec![RemoteLine {
            key: "7:water".into(),
            fluid: true,
            count: 2_500,
            craftable: false,
        }],
        ..TerminalView::default()
    };
    vui.adopt_remote_vault(&g, pos, Some(view), true);
    let take = |amount| UiAction::VaultTake {
        fluid: true,
        key: 7,
        amount,
    };
    vui.ui
        .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
    assert!(vui.online_vault_action(&g, &take(1_000)));
    assert!(vui.take_vault_ops().is_empty());
    assert!(vui.take_vault_notice().is_some());
    let bucket = g.items().id(mw_play::EMPTY_BUCKET).unwrap();
    vui.ui.with_survival(|s| {
        s.inv.selected = 0;
        s.inv.inv.set(0, Some(mw_items::ItemStack::new(bucket, 2)));
    });
    assert!(vui.online_vault_action(&g, &take(2_500)));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::TakeFluid {
                slot: 0,
                fluid: "water".into(),
                buckets: 2,
            }
        )]
    );
}

#[test]
fn online_craft_grid_previews_from_server_stock_and_crafts_by_command() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos), &mut Vec::new());
    let view = TerminalView {
        lines: vec![RemoteLine {
            key: "log".into(),
            fluid: false,
            count: 8,
            craftable: false,
        }],
        ..TerminalView::default()
    };
    vui.adopt_remote_vault(&g, pos, Some(view), true);
    // 中键选网络里的原木，左键放进中间的合成格，再点成品。
    let row = page(&mut vui).cell_rect(0);
    click(&mut vui, &g, row, Button::Middle);
    let cell = page(&mut vui).craft_cell_rect(4);
    click(&mut vui, &g, cell, Button::Left);
    let result = page(&mut vui).result_rect();
    click(&mut vui, &g, result, Button::Left);
    let mut pattern: [Option<String>; 9] = Default::default();
    pattern[4] = Some("log".into());
    let op = VaultOp::Craft {
        pattern: Box::new(pattern),
        all: false,
    };
    assert_eq!(vui.take_vault_ops(), vec![([1, 2, 3], op)]);
}

/// 在页面上点一下，页面交出的动作照游戏里那样转给联机终端。
fn click(vui: &mut VoxelUi, g: &VoxelGame, at: Rect, button: Button) {
    let (x, y) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
    let mut bag = mw_items::PlayerInv::new();
    let s = page(vui);
    s.event(&UiEvent::Move { x, y }, g.items(), &mut bag);
    let press = UiEvent::Press {
        button,
        shift: false,
    };
    for action in page(vui).event(&press, g.items(), &mut bag) {
        assert!(vui.online_vault_action(g, &action));
    }
}

fn page(vui: &mut VoxelUi) -> &mut mw_ui::VaultScreen {
    match &mut vui.ui.ui.screen {
        Screen::Vault(s) => s,
        _ => panic!("终端页没开"),
    }
}
