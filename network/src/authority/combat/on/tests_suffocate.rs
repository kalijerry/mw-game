//! 服务端敌怪实心方块窒息测试：实心不透明方块致死并掉落战利品，玻璃/水/空气不窒息。

use super::ground::flag_table;
use super::*;
use crate::authority::wildlife::Wildlife;
use crate::authority::TerrainModule;
use mw_mod_combat::host::{MOB_KINDS, MOB_SPEC, MOB_WANDERER_KIND};
use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{MemoryStore, ModuleSet, Residency, WorldConfig};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// 构造含空气(0)、泥土(1)、玻璃(2)、水(3)的平地服务端；在 `(3, 6, 2)` 放指定头部方块。
fn make_suffocate_authority(head_block: BlockId) -> (crate::authority::state::AuthorityState, u64) {
    let names = vec![
        "base:air".to_owned(),
        "base:dirt".to_owned(),
        "base:glass".to_owned(),
        "base:water".to_owned(),
    ];
    let blocks = Arc::new(NameTable::from_names(names.clone()));
    let items = Arc::new(NameTable::from_names(vec!["base:bone".to_owned()]));
    let mut chunks = BTreeMap::new();
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 4, z), BlockId(1));
        }
    }
    chunk.set(LocalPos::new(3, 6, 2), head_block);
    chunks.insert(ChunkPos::new(0, 0, 0), chunk);

    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*blocks).clone(), chunks));
    modules.add(DropsModule);
    let world = modules
        .build(WorldConfig {
            seed: 11,
            tick_ms: 50,
            ..WorldConfig::default()
        })
        .unwrap();
    let pubs = Arc::new(RwLock::new(BTreeMap::new()));
    let mut st = crate::authority::state::AuthorityState::for_test(
        world,
        blocks,
        items,
        pubs,
        BTreeMap::new(),
    );
    st.wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        11,
        0,
        &BTreeSet::from([ChunkPos::new(0, 0, 0)]),
        Default::default(),
        &MOB_KINDS.map(|k| (k, MOB_SPEC)),
    )
    .unwrap();
    st.combat = Some(CombatServer {
        trail: Default::default(),
        host: CombatHost::new(11),
        last_ms: 0,
        hits: VecDeque::new(),
        flags: flag_table(&names).unwrap(),
        hulls: crate::authority::block_table::WalkDefs::hulls(&names)
            .unwrap()
            .into(),
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
        sites: super::sites::SiteScan::new(&names),
        owners: Default::default(),
        told: Vec::new(),
    });
    let mob_id = st
        .wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [3_500, 5_000, 2_500],
            Residency::Ephemeral,
        )
        .unwrap();
    (st, mob_id)
}

#[test]
fn server_solid_opaque_block_suffocates_mob_marks_hurt_kills_and_drops_loot() {
    let (mut st, mob_id) = make_suffocate_authority(BlockId(1));
    // 第一刻（50 ms）：无在线玩家时也会结算窒息，触发红闪序号递增。
    st.world.step().unwrap();
    st.step_combat().unwrap();
    assert_eq!(st.wildlife.encode_hurt_seqs_for_test(mob_id), 1);
    assert!(st.wildlife.actor_record(mob_id).is_some());

    // 推进至 4500 ms（共 90 刻）：10 点血敌怪在 4500 ms 窒息死亡并在原地掉落骨头。
    for _ in 1..90 {
        st.world.step().unwrap();
        st.step_combat().unwrap();
    }
    assert!(
        st.wildlife.actor_record(mob_id).is_none(),
        "敌怪应已窒息死亡"
    );
    let (_, drops) = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .expect("drops");
    assert!(drops.drop_count >= 1, "窒息死亡后应按常规掉落战利品");
}

#[test]
fn server_glass_water_and_air_do_not_suffocate_mob() {
    for head in [BlockId(0), BlockId(2), BlockId(3)] {
        let (mut st, mob_id) = make_suffocate_authority(head);
        for _ in 0..40 {
            st.world.step().unwrap();
            st.step_combat().unwrap();
        }
        assert_eq!(
            st.wildlife.encode_hurt_seqs_for_test(mob_id),
            0,
            "非实心不透明方块 {head:?} 不得触发窒息"
        );
        assert!(st.wildlife.actor_record(mob_id).is_some());
    }
}
