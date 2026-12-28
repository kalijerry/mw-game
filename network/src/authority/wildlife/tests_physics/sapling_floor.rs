//! 保苗规则也管枯萎的树叶：砍掉树干后大部分叶子是自己枯掉的，不经过玩家拆方块。

use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TERRAIN_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

/// `[7,70,3]` 处的树叶按概率不掉树苗，但 `7 + 3 + 3*70` 被 11 整除，是保苗格。
/// 砍掉它旁边的原木等它枯萎，返回掉落物个数。
fn decay_one_leaf(floor: bool) -> usize {
    let blocks = Arc::new(NameTable::from_names(
        ["air", "stone", "log", "leaves"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let items = Arc::new(NameTable::from_names(
        ["fiber", "sapling_oak"].map(|n| format!("base:{n}")).into(),
    ));
    let at = ChunkPos::new(0, 4, 0);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(7, 6, 3), BlockId(3));
    chunk.set(LocalPos::new(8, 6, 3), BlockId(2));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), [(at, chunk)].into()));
    set.add(mw_mod_drops::DropsModule);
    let config = WorldConfig {
        tick_ms: 50,
        ..Default::default()
    };
    let world = set.build(config).unwrap();
    let mut st =
        AuthorityState::for_test(world, blocks, items, Default::default(), Default::default());
    let mut cat = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(
        r#"{"items":[{"key":"sapling_oak","name":"橡树苗","category":"material","max_stack":64,"color":1}]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    let (items, recipes) = cat.build().unwrap();
    st.players = crate::authority::players::Players::new(Arc::new(items), Arc::new(recipes));
    st.catalog.explicit_items = true;
    Arc::get_mut(&mut st.catalog.block_table)
        .unwrap()
        .sapling_floor = floor;
    let run = |st: &mut AuthorityState, steps: u32| {
        for _ in 0..steps {
            st.world.advance(60).unwrap();
            st.step_physics().unwrap();
        }
    };
    run(&mut st, 2);
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: 100,
            expected_revision: rev,
            payload: b"place 8 70 3 base:air".to_vec(),
        })
        .unwrap();
    st.mark_chunk_dirty(at);
    run(&mut st, 80);
    st.world
        .snapshot_of::<mw_mod_drops::DropsSnapshot>(mw_mod_drops::DROPS_ID)
        .unwrap()
        .1
        .drops
        .len()
}

#[test]
fn a_decayed_floor_leaf_drops_a_sapling_only_with_the_rule() {
    assert_eq!(decay_one_leaf(false), 0);
    assert_eq!(decay_one_leaf(true), 1);
}
