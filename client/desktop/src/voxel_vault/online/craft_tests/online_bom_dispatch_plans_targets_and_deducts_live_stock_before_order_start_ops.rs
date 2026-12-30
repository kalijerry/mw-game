//! 从 `craft_tests` 拆出：`online_bom_dispatch_plans_targets_and_deducts_live_stock_before_order_start`。

use super::*;

#[test]
fn online_bom_dispatch_plans_targets_and_deducts_live_stock_before_order_start() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos), &mut Vec::new());

    // 库网已有 1 个 plank，待派单目标是 plank ×3 与 stick ×4。
    let initial = TerminalView {
        lines: vec![
            RemoteLine {
                key: "plank".into(),
                fluid: false,
                count: 1,
                craftable: true,
            },
            RemoteLine {
                key: "stick".into(),
                fluid: false,
                count: 0,
                craftable: true,
            },
        ],
        ..TerminalView::default()
    };
    vui.adopt_remote_vault(&g, pos, Some(initial.clone()), true);
    assert!(vui.online_vault_action(
        &g,
        &UiAction::VaultOrderDispatchPlan {
            targets: vec![("plank".into(), 3), ("stick".into(), 4)],
            local_steps: Vec::new(),
            missing_patterns: Vec::new(),
        }
    ));
    // 已有 1 个 plank，第一个 PlanAsk 自动扣减为 2！
    let ask1 = vui.online_plan_ask().expect("plan ask 1");
    assert_eq!((ask1.item.as_str(), ask1.qty), ("plank", 2));
    vui.adopt_remote_vault(
        &g,
        pos,
        Some(TerminalView {
            plan: Some(RemotePlan {
                forming_wait: None,
                ask: ask1,
                rows: Vec::new(),
                ready: true,
            }),
            ..initial.clone()
        }),
        false,
    );
    // 自动推进到第二个目标 stick ×4。
    let ask2 = vui.online_plan_ask().expect("plan ask 2");
    assert_eq!((ask2.item.as_str(), ask2.qty), ("stick", 4));
    vui.adopt_remote_vault(
        &g,
        pos,
        Some(TerminalView {
            plan: Some(RemotePlan {
                forming_wait: None,
                ask: ask2,
                rows: Vec::new(),
                ready: true,
            }),
            ..initial
        }),
        false,
    );
    assert_eq!(vui.online_plan_ask(), None);
    let Screen::Vault(v) = &vui.ui.ui.screen else {
        panic!("expected vault screen");
    };
    assert!(v.dispatch_modal_open(), "两项预演完成后应打开确认弹窗");

    // 确认派单前若远端库存已更新到 plank ×2，再次实时扣减后只对 stick ×4 发起 OrderStart！
    vui.adopt_remote_vault(
        &g,
        pos,
        Some(TerminalView {
            lines: vec![
                RemoteLine {
                    key: "plank".into(),
                    fluid: false,
                    count: 2,
                    craftable: true,
                },
                RemoteLine {
                    key: "stick".into(),
                    fluid: false,
                    count: 0,
                    craftable: true,
                },
            ],
            ..TerminalView::default()
        }),
        false,
    );
    assert!(vui.online_vault_action(
        &g,
        &UiAction::VaultOrderDispatchConfirm {
            targets: vec![("plank".into(), 2), ("stick".into(), 4)],
        }
    ));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::OrderStart {
                item: "stick".into(),
                qty: 4,
            }
        )]
    );
    let _ = ItemStack::new(g.items().id("plank").unwrap(), 1);
}
