//! 联机库网终端合成、连锁合成与 BOM 多目标工单预演/派发测试。

use super::*;
use mw_items::{ItemStack, Kind};
use mw_net::{RemoteLine, RemotePlan};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::{Screen, UiAction};

/// 联机局里一个区块都不给：只用方块表、物品表和配方，不开世界。
struct NoChunks;

impl mw_world::ChunkSource for NoChunks {
    fn generate(&self, _: mw_world::ChunkPos) -> mw_world::Chunk {
        unreachable!("不要区块")
    }
    fn try_generate(&self, _: mw_world::ChunkPos) -> Option<mw_world::Chunk> {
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
        threads: 1,
        ..StreamConfig::default()
    };
    VoxelGame::open_remote(
        &Default::default(),
        std::sync::Arc::new(NoChunks),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap()
}

#[test]
fn online_terminal_crafts_and_chains_via_vault_ops() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos), &mut Vec::new());

    // 找一个 3×3 以内的有序配方并构造对应库网库存。
    let (pattern, rid, need) = {
        let r = g
            .recipes()
            .all()
            .iter()
            .find(|r| {
                matches!(&r.kind, Kind::Shaped { w, h, .. } if *w <= 3 && *h <= 3)
                    && (r.station == "hand" || r.station == "workbench")
            })
            .expect("至少有一条合成格有序配方");
        let Kind::Shaped { w, cells, .. } = &r.kind else {
            unreachable!()
        };
        let mut p = [None; 9];
        for (i, c) in cells.iter().enumerate() {
            p[(i / w) * 3 + i % w] = c.map(|c| c.0);
        }
        (p, r.id.clone(), r.ingredients())
    };
    let lines = need
        .iter()
        .map(|s| RemoteLine {
            key: g.items().get(s.item).key.clone(),
            fluid: false,
            count: u64::from(s.count * 3),
            craftable: false,
        })
        .collect();
    vui.adopt_remote_vault(
        &g,
        pos,
        Some(TerminalView {
            lines,
            ..TerminalView::default()
        }),
        true,
    );
    vui.ui
        .with_survival(|s| *s.inv = mw_items::PlayerInv::new());

    let key_pattern = pattern.map(|k| k.map(|id| g.items().get(ItemId(id)).key.clone()));

    // 纯库网库存足够时：单步与批量均沿用 VaultOp::Craft { pattern, all } 兼容既有线协议。
    assert!(vui.online_vault_action(
        &g,
        &UiAction::VaultCraft {
            pattern,
            all: false,
        }
    ));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::Craft {
                pattern: Box::new(key_pattern.clone()),
                all: false,
            }
        )]
    );

    assert!(vui.online_vault_action(&g, &UiAction::VaultCraft { pattern, all: true }));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::Craft {
                pattern: Box::new(key_pattern),
                all: true,
            }
        )]
    );

    // 联合料池（库网仅放 1 批，玩家背包补 2 批）：批量合成发送 VaultOp::CraftRecipe { pull_player: true }。
    let partial_lines = need
        .iter()
        .map(|s| RemoteLine {
            key: g.items().get(s.item).key.clone(),
            fluid: false,
            count: u64::from(s.count),
            craftable: false,
        })
        .collect();
    vui.adopt_remote_vault(
        &g,
        pos,
        Some(TerminalView {
            lines: partial_lines,
            ..TerminalView::default()
        }),
        false,
    );
    vui.ui.with_survival(|s| {
        for ing in &need {
            s.give_all([ItemStack::new(ing.item, ing.count * 2)]);
        }
    });
    assert!(vui.online_vault_action(&g, &UiAction::VaultCraft { pattern, all: true }));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::CraftRecipe {
                recipe_id: rid.clone(),
                batches: 3,
                pull_player: true,
            }
        )]
    );

    // 连锁合成：透传稳定 recipe_id 步骤列表。
    let steps = vec![(rid, 2)];
    assert!(vui.online_vault_action(
        &g,
        &UiAction::VaultChainCraft {
            steps: steps.clone(),
            pull_player: true,
        }
    ));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::ChainCraft {
                steps,
                pull_player: true,
            }
        )]
    );
}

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
