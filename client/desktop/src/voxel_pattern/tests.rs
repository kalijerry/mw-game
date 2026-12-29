//! 联机的编码终端和供料终端：界面动作发成哪条盘卡命令。
//! 写卡、放回、取下在服务端的结果见 network 的 `authority::factory::vault::tests::gear`。

use super::*;
use mw_items::{ItemId, Kind};
use mw_net::{DraftNames, GearOp, RemotePage, RemoteProvider, TerminalView, VaultOp};
use mw_stream::StreamConfig;
use mw_ui::Screen;
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct Pending;
impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!("这个测试用不到区块")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 只当物品表和配方表用的联机客户端，不开世界。
fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Pending),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap()
}

fn id(g: &VoxelGame, key: &str) -> u32 {
    g.items().id(key).unwrap().0
}

fn hold(vui: &mut VoxelUi, slot: usize, item: u32) {
    vui.ui.with_survival(|s| {
        s.inv.inv.set(slot, Some(ItemStack::new(ItemId(item), 1)));
        s.inv.selected = slot;
    });
}

fn ops(vui: &mut VoxelUi) -> Vec<VaultOp> {
    vui.take_vault_ops().into_iter().map(|o| o.1).collect()
}

fn page(page: RemotePage) -> Option<TerminalView> {
    Some(TerminalView {
        page: Some(page),
        ..TerminalView::default()
    })
}

#[test]
fn card_window_actions_become_gear_commands() {
    let mut g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    vui.ui.with_survival(|s| *s.inv = PlayerInv::new());
    let encoder = BlockPos::new(1, 2, 3);
    let blanks = RemotePage::Encoder { blanks: 0 };
    vui.adopt_remote_vault(&g, encoder, page(blanks), true);
    assert!(matches!(vui.ui.ui.screen, Screen::Pattern(_)));

    // 取一条有序的工作台配方照着摆。
    let mut cells = PatternCells::default();
    for r in g.recipes().all() {
        if let Kind::Shaped { w, cells: c, .. } = &r.kind {
            for (i, item) in c.iter().enumerate() {
                cells.inputs[i / w * 3 + i % w] = item.map(|i| (i.0, 1));
            }
            break;
        }
    }
    let named = |c: Option<(u32, u32)>| c.map(|(k, n)| (g.items().get(ItemId(k)).key.clone(), n));
    let draft = DraftNames {
        processing: false,
        inputs: cells.inputs.map(named),
        outputs: cells.outputs.map(named),
        ..DraftNames::default()
    };
    let write = UiAction::PatternWrite(Box::new(cells));

    // 背包和网络里都没有空白卡：本机直接拦下。
    vui.vault_action(&mut g, &write);
    assert!(ops(&mut vui).is_empty());

    hold(&mut vui, 1, id(&g, "vault_rcard_blank"));
    vui.vault_action(&mut g, &write);
    assert_eq!(
        ops(&mut vui),
        vec![VaultOp::Gear(GearOp::CardWrite {
            draft: Box::new(draft),
            blank: Some(1),
        })]
    );

    let provider = [4, 5, 6];
    let group = RemoteProvider {
        pos: provider,
        block: "base:vault_assembler".into(),
        cards: vec![None; 3],
    };
    let feed = BlockPos::new(4, 2, 3);
    vui.adopt_remote_vault(&g, feed, page(RemotePage::Providers(vec![group])), true);
    let Screen::Providers(s) = &vui.ui.ui.screen else {
        panic!("供料终端应当开分组窗口")
    };
    assert_eq!(s.groups().len(), 1);
    hold(&mut vui, 3, id(&g, "vault_rcard_asm"));
    vui.vault_action(&mut g, &UiAction::PatternPut { group: 0, slot: 2 });
    vui.vault_action(&mut g, &UiAction::PatternTake { group: 0, slot: 2 });
    assert_eq!(
        ops(&mut vui),
        vec![
            VaultOp::Gear(GearOp::CardInsert {
                provider,
                card: 2,
                slot: 3,
                stack: Default::default(),
            }),
            VaultOp::Gear(GearOp::CardEject { provider, card: 2 }),
        ]
    );
}
