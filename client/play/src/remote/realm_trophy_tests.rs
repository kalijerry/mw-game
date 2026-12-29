//! 六厅纪念台客户端接线测试：六种纪念台均能摆放、挖回且右键已摆台座转发 `ToolUse`。

use super::tests::remote;
use super::RemoteCmd;
use mw_packs::realm_trophy::REALM_TROPHIES;
use mw_player::{CellVec, UseAction};
use mw_sandbox::mapping::{block_for_item, drop_for_block};
use mw_world::{BlockPos, BlockRegistry, Chunk};

#[test]
fn placed_realm_trophies_forward_tool_use_and_roundtrip_items() {
    let mut game = remote();
    let (items, _) = crate::default_items().unwrap();
    let mut chunk = Chunk::default();
    for (i, (block, _)) in REALM_TROPHIES.iter().enumerate() {
        let key = format!("realm_trophy_{}", i + 1);
        let id = game.registry.lookup(block).expect(block);
        assert!(game.registry.is_usable(id), "{block}");
        assert!(game.registry.is_solid(id), "{block}");
        assert_eq!(
            block_for_item(&*game.registry, &key).as_deref(),
            Some(*block)
        );
        assert_eq!(drop_for_block(&items, block).as_deref(), Some(key.as_str()));
        chunk.set(BlockPos::new(i as i64 + 1, 3, 3).local(), id);
    }
    let at = BlockPos::new(1, 3, 3);
    game.apply_remote_chunk(at.chunk(), chunk);
    for i in 1..=6i64 {
        let act = Some(UseAction::Use(CellVec::new(i, 3, 3)));
        assert!(game.pick_remote_use(act));
        assert_eq!(
            game.remote_use_cmds(),
            [RemoteCmd::ToolUse { pos: [i, 3, 3] }]
        );
    }
}
