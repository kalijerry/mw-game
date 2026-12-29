//! 地址簿联机右键转发测试：不对着可用方块时发 `ToolUse`，对着可用方块时让出右键。

use super::tests::remote;
use super::*;
use crate::{Mode, Survival};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player::{CellVec, UseAction};

#[test]
fn gate_address_book_forwards_tool_use_unless_aimed_at_usable_block() {
    let mut game = remote();
    let items = ItemRegistry::from_json(
        r#"{"items":[{"key":"gate_address_book","name":"地址簿","category":"other"}]}"#,
    )
    .unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let book = items.id("gate_address_book").unwrap();
    inv.inv.set(0, Some(ItemStack::new(book, 1)));
    inv.select(0);
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let use_block = Some(UseAction::Use(CellVec::new(4, 3, 3)));
    assert!(!game.pick_remote_compass(true, use_block, Some(&s)));
    assert!(!game.pick_remote_compass(false, None, Some(&s)));
    assert!(game.pick_remote_compass(true, None, Some(&s)));
    assert!(matches!(
        game.remote_use_cmds().as_slice(),
        [RemoteCmd::ToolUse { .. }]
    ));
}
