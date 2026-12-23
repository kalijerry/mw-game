//! 核对 `mw-play` 当前物品表与 `mw-container-migration` 冻结旧表及编码的兼容性。
use mw_container_migration::codec::{slot, Reader};
use mw_container_migration::legacy::table;
use mw_container_migration::Legacy;
use mw_items::ItemStack;
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_save::WorldMeta;

#[test]
fn item_bytes_round_trip_across_catalogs_without_serializing_handles() {
    let (first, _) = crate::default_items().unwrap();
    let (second, _) = crate::default_items().unwrap();
    let raw = ItemStack::new(first.id("stone").unwrap(), 2);
    let a = first.with_entry(raw, "a", Some(Vec::new()));
    let b = first.with_entry(a, "x", Some(vec![0, 255]));
    let mut bytes = Vec::new();
    slot(&mut bytes, Some(b), &first).unwrap();
    assert_eq!(
        bytes,
        b"\x05\0stone\x02\0\0\0\x02\0\0\0\x01\0a\0\0\0\0\x01\0x\x02\0\0\0\0\xff"
    );
    let mut r = Reader(&bytes);
    let decoded = r.slot(&second, false).unwrap().unwrap();
    r.finish().unwrap();
    assert_eq!(decoded.count, 2);
    assert_ne!(decoded.data, b.data);
    assert_eq!(second.entry(decoded, "a").unwrap(), Vec::<u8>::new());
    assert_eq!(second.entry(decoded, "x").unwrap(), [0, 255]);
    let mut duplicate = bytes.clone();
    duplicate[24] = b'a';
    assert!(Reader(&duplicate).slot(&second, false).is_err());
    for end in 0..bytes.len() {
        assert!(Reader(&bytes[..end]).slot(&second, false).is_err());
    }
}

#[cfg(all(
    feature = "factory",
    feature = "vault",
    feature = "farm",
    feature = "husbandry",
    feature = "combat"
))]
#[test]
fn frozen_order_matches_all_24_builtin_combinations() {
    let (content, _) = mw_content::default_items().unwrap();
    for mask in 0..32 {
        if mask & 3 == 2 {
            continue;
        }
        let mut packs = Vec::new();
        let ids = crate::pack::PackConfig::from_flags(
            mask & 1 != 0,
            mask & 2 != 0,
            mask & 4 != 0,
            mask & 8 != 0,
            mask & 16 != 0,
        )
        .enabled_ids();
        crate::packs::append_builtin_packs(&mut packs, &ids);
        let (items, _) =
            crate::registry_setup::build_catalog(mask & 1 != 0, mask & 2 != 0, &packs, &[])
                .unwrap();
        // 旧表里的每一件都在，先后次序不变。之后加的物品插在哪里、有多少都可以。
        let frozen = table(mask, true);
        let old: std::collections::BTreeSet<_> = frozen.iter().copied().collect();
        let keys: Vec<_> = items
            .ids()
            .map(|id| items.get(id).key.as_str())
            .filter(|k| old.contains(k))
            .collect();
        assert_eq!(frozen, keys, "组合 {mask}");
        // 关掉的包不会漏进来：别的包的旧物品不在表里。骨头这类内容包也登记的，随工厂包进来。
        let foreign: Vec<_> = table(31, true)
            .into_iter()
            .filter(|k| !old.contains(k) && items.id(k).is_some())
            .filter(|k| mask & 1 == 0 || content.id(k).is_none())
            .collect();
        assert!(foreign.is_empty(), "组合 {mask} 多出 {foreign:?}");
        // 工厂和库网都开时，内容包的物品一件不少。
        let lost = content
            .ids()
            .map(|id| content.get(id).key.as_str())
            .find(|k| items.id(k).is_none());
        if mask & 3 == 3 {
            assert_eq!(lost, None, "组合 {mask}");
        }
        assert_eq!(items.id("freq_chest").is_some(), mask & 1 != 0);
    }
}

#[cfg(feature = "vault")]
#[test]
fn use_original_catalog_and_reject_unresolved_empty_record() {
    let (items, _) = crate::default_items().unwrap();
    let mut meta = WorldMeta::default();
    meta.records
        .insert(RECORD_KEY.into(), "base:stable packs=factory,vault".into());
    meta.names =
        mw_world::NameTable::from_names(vec!["base:chest".into(), "base:chest_iron".into()]);
    let mut old = Legacy::new(&meta);
    assert_eq!(old.resolve(12, &items).unwrap(), items.id("wire").unwrap());
    assert_eq!(
        old.resolve(175, &items).unwrap(),
        items.id("cable_t0").unwrap()
    );
    meta.names = mw_world::NameTable::from_names(vec![
        "base:chest_iron".into(),
        mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED.into(),
    ]);
    assert_eq!(
        Legacy::new(&meta).resolve(175, &items).unwrap(),
        items.id("wooden_door").unwrap()
    );
    meta.records
        .insert(RECORD_KEY.into(), WorldProfile::stable().encode());
    assert!(Legacy::new(&meta).resolve(12, &items).is_err());
}
