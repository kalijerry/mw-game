//! 从 `wonders_ext` 拆出：`wonder_loot_keys_valid_and_site_pack_ext_stub_works`。

use super::*;

#[test]
fn wonder_loot_keys_valid_and_site_pack_ext_stub_works() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-sandbox/data/themes");
    let mut valid_keys = BTreeSet::new();
    for entry in std::fs::read_dir(dir).expect("read sandbox themes") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(path).unwrap();
        let mut rest = text.as_str();
        while let Some(idx) = rest.find("\"key\"") {
            rest = &rest[idx + 5..];
            let Some(after) = rest.trim_start().strip_prefix(':') else {
                continue;
            };
            let after = after.trim_start();
            if let Some(body) = after.strip_prefix('"') {
                if let Some(end) = body.find('"') {
                    valid_keys.insert(body[..end].to_owned());
                    rest = &body[end + 1..];
                }
            }
        }
    }
    let pools = [
        (0u16, CHEST_CITADEL_TREASURY),
        (0, CHEST_CITADEL_BARRACKS),
        (1, CHEST_ARCH_INN),
        (1, CHEST_ARCH_CARGO),
        (2, CHEST_RING_VAULT),
        (3, CHEST_OBELISK_RELIC),
        (3, 0x3FF),
    ];
    let empty_ext = SitePackExt::default();
    assert!(empty_ext.is_empty());
    for (arch, tag) in pools {
        let a = wonder_chest_loot(2026, SITE_VERSION, 0x1234_5678, arch, tag);
        let b = wonder_chest_loot_with_ext(2026, SITE_VERSION, 0x1234_5678, arch, tag, &empty_ext);
        assert_eq!(a, b);
        assert!(!a.is_empty());
        for e in a {
            assert!(
                valid_keys.contains(e.item),
                "arch={arch} tag=0x{tag:x} 非法底座物品键 {}",
                e.item
            );
            assert!(e.count > 0);
        }
    }

    // 测试桩注入额外原型、房间变体与掉落回调（零外部玩法包依赖）。
    const STUB_BIOMES: &[Biome] = &[Biome::Meadow];
    const STUB_TAGS: &[Tag] = &[Tag::InscriptionAltar];
    const STUB_PIECES: &[Piece] = &[];
    let ext = SitePackExt {
        extra_archetypes: vec![ArchetypeDef {
            id: "stub_meadow_shrine",
            tier: Tier::Wonder,
            weight: 100,
            min_radius: 256,
            allowed_biomes: STUB_BIOMES,
        }],
        extra_modules: vec![RoomModuleDef {
            id: "stub_altar_room",
            socket: SocketClass::Arch,
            min: [-3, 0, -3],
            max: [3, 5, 3],
            ports: &[],
            pieces: STUB_PIECES,
            tags: STUB_TAGS,
        }],
        extra_loot: vec![(CHEST_RING_VAULT, stub_loot)],
    };
    assert!(!ext.is_empty());
    assert_eq!(
        ext.matching_archetypes(Tier::Wonder, [400, 0], Biome::Meadow)
            .len(),
        1
    );
    assert!(ext
        .matching_archetypes(Tier::Wonder, [100, 0], Biome::Meadow)
        .is_empty());
    assert_eq!(ext.modules_for(SocketClass::Arch).len(), 1);
    let base_len = wonder_chest_loot(2026, SITE_VERSION, 99, 2, CHEST_RING_VAULT).len();
    let ext_loot = wonder_chest_loot_with_ext(2026, SITE_VERSION, 99, 2, CHEST_RING_VAULT, &ext);
    assert_eq!(ext_loot.len(), base_len + 1);
    assert_eq!(ext_loot.last().unwrap().item, "quartz");
}
