//! 出生点复核与回退规则的单元测试。

use super::*;
use crate::authority::{hash_ticket, TerrainModule};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{BlockId, Chunk, LocalPos, NameTable};
use std::sync::Arc;

#[test]
fn stored_spawn_and_fallback_require_real_ground() -> Result<()> {
    let ticket = [41; 32];
    let pos = ChunkPos::new(0, 0, 0);
    // 存档编号有意与生成器不同。前五列都应跳过，最后一列才有落脚点。
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:water".into(),
        "base:lava".into(),
        "base:water_flow1".into(),
        "base:lava_flow1".into(),
        "base:grass_tuft".into(),
        "base:stone".into(),
    ]));
    for with_ground in [false, true] {
        let mut chunk = Chunk::default();
        for x in 0..if with_ground { 6 } else { 5 } {
            chunk.set(LocalPos::new(x, 0, 0), BlockId(u32::from(x) + 1));
        }
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new((*names).clone(), [(pos, chunk)].into()));
        let mut st = AuthorityState::for_test(
            modules.build(WorldConfig::default()).unwrap(),
            names.clone(),
            names.clone(),
            Default::default(),
            Default::default(),
        );
        st.server.spawn = Some([0, 0, 0]);
        st.grants.grant(hash_ticket(&ticket), PlayerId(1), 1, pos)?;
        if with_ground {
            assert_eq!(find_spawn(&st, &ticket)?, BlockPos::new(5, 1, 0));
        } else {
            assert!(find_spawn(&st, &ticket).is_err());
        }
    }
    Ok(())
}

#[test]
fn content_floors_and_shallow_water_are_standable() -> Result<()> {
    let ticket = [42; 32];
    let pos = ChunkPos::new(0, 0, 0);
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:water".into(),
        "base:cleanroom_panel".into(),
        "base:sand".into(),
    ]));
    // 厂房地板不在地形表里；沙地上一格静水要能站，两格深不行。
    let cases: [(&[u32], bool); 3] = [(&[2], true), (&[3, 1], true), (&[3, 1, 1], false)];
    for (column, stands) in cases {
        let mut chunk = Chunk::default();
        for (y, id) in column.iter().enumerate() {
            chunk.set(LocalPos::new(0, y as u8, 0), BlockId(*id));
        }
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new((*names).clone(), [(pos, chunk)].into()));
        let mut st = AuthorityState::for_test(
            modules.build(WorldConfig::default()).unwrap(),
            names.clone(),
            names.clone(),
            Default::default(),
            Default::default(),
        );
        st.server.spawn = Some([0, 0, 0]);
        st.grants.grant(hash_ticket(&ticket), PlayerId(1), 1, pos)?;
        let found = find_spawn(&st, &ticket);
        assert_eq!(found.is_ok(), stands, "{column:?}");
    }
    Ok(())
}
