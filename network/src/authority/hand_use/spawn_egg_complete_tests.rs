use crate::authority::wildlife::Wildlife;
use mw_items::Catalog;
use mw_packs::spawn_eggs;
use mw_runtime::MemoryStore;
use mw_world::ChunkPos;
use std::collections::BTreeSet;

#[test]
fn every_registered_creature_has_a_spawn_egg() {
    let mut cat = Catalog::default();
    spawn_eggs::append_for_ids(&mut cat, &["husbandry", "combat"]).unwrap();
    let (items, recipes) = cat.build().unwrap();
    assert!(recipes.all().is_empty(), "召唤卵不得有合成配方");

    let reg = mw_packs::builtin();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &reg.manifests()).unwrap();
    let pack_kinds: Vec<_> = reg
        .actor_kinds(&plan)
        .into_iter()
        .map(|k| (k.kind, k.spec))
        .collect();
    let base_kinds = [
        mw_transport::BOAT_KIND,
        mw_transport::CART_KIND,
        mw_crew::DRONE_KIND,
        mw_crew::TRUCK_KIND,
        mw_transport::MOUNT_KIND,
        mw_village::PACK_BEAST_KIND,
        mw_mainline::ENTITY_RIFT_SENTINEL,
        mw_mainline::ENTITY_SANCTUM_WARDEN,
        mw_village::VILLAGER_KIND,
        "base:wanderer",
        mw_village::WANDERING_TRADER_KIND,
    ];
    let loaded = BTreeSet::from([ChunkPos::new(0, 4, 0)]);
    let mut wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        0,
        0,
        &loaded,
        Default::default(),
        &pack_kinds,
    )
    .unwrap();
    for kind in base_kinds
        .into_iter()
        .chain(pack_kinds.iter().map(|(k, _)| *k))
    {
        if !spawn_eggs::is_spawnable_creature(kind) {
            assert_eq!(spawn_eggs::item_key_for_kind(kind), None);
            continue;
        }
        let key = spawn_eggs::item_key_for_kind(kind).unwrap();
        let id = items
            .id(&key)
            .unwrap_or_else(|| panic!("生物 {kind} 缺少召唤卵 {key}"));
        assert_eq!(spawn_eggs::kind_for_item(&key).as_deref(), Some(kind));
        assert!(recipes.makers(id).is_empty(), "{key} 不应有配方");
        assert!(
            wildlife.summon(kind, [500, 64_000, 500], None).is_some(),
            "召唤卵 {key} 对应的生物 {kind} 未在权威端登记"
        );
    }
}
