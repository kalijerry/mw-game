use mw_coord::Coord;
use mw_village::village_life_codec::{
    GolemKind, GolemRecord, LifeCodecError, VillageLifeLedger, VillagerLifeEntry,
    DEFAULT_BREED_COOLDOWN_MS, LIFE_LEDGER_MAGIC, LIFE_LEDGER_VERSION,
};
use mw_village::village_styles::{VillageStyle, WorkstationKind};
use mw_village::villager_life::{RestockTracker, BREED_FOOD_THRESHOLD, IRON_GOLEM_COOLDOWN_MS};
use mw_village::Profession;

fn sample_ledger() -> VillageLifeLedger {
    let far_x: Coord = 10_000_000_000;
    let far_z: Coord = -10_000_000_000;
    let mut ledger =
        VillageLifeLedger::new(42, VillageStyle::AutumnGrove, Some([far_x, 64, far_z]));
    ledger.last_iron_golem_spawn_ms = Some(120_000);

    let mut v1 = VillagerLifeEntry::new_adult(10);
    v1.record.claim_bed([far_x + 2, 64, far_z - 3]);
    v1.record
        .claim_workstation([far_x + 5, 64, far_z], WorkstationKind::Lectern);
    v1.record.xp = 30;
    v1.record.food_points = BREED_FOOD_THRESHOLD + 4;
    v1.record.restock = RestockTracker {
        day: 7,
        used_today: 2,
        last_slot: Some(1),
    };
    v1.breed_cooldown_until_ms = Some(420_000);
    v1.last_sleep_day = Some(6);
    v1.last_gather_day = Some(7);

    let mut v2 = VillagerLifeEntry::new_adult(20);
    v2.record.is_child = true;
    v2.record.bed = Some([Coord::MIN, 64, Coord::MAX]);
    v2.last_sleep_day = Some(7);

    // 故意乱序插入，验证编码时按编号升序规范化输出。
    ledger.upsert_villager(v2);
    ledger.upsert_villager(v1);

    ledger.upsert_golem(GolemRecord {
        id: 200,
        kind: GolemKind::Snow,
        home: [far_x - 4, 65, far_z + 4],
        spawned_ms: 90_000,
        player_built: true,
        patrol_radius: 16,
        hp: 40,
        last_engaged_ms: None,
    });
    ledger.upsert_golem(GolemRecord {
        id: 100,
        kind: GolemKind::Iron,
        home: [far_x, 64, far_z + 1],
        spawned_ms: 120_000,
        player_built: false,
        patrol_radius: 24,
        hp: 100,
        last_engaged_ms: Some(125_000),
    });
    ledger
}

#[test]
fn roundtrip_preserves_all_fields_and_64bit_coords() {
    let ledger = sample_ledger();
    let encoded = ledger.encode_binary();
    assert_eq!(&encoded[..4], &LIFE_LEDGER_MAGIC);
    assert_eq!(encoded[4], LIFE_LEDGER_VERSION);

    let decoded = VillageLifeLedger::decode_binary(&encoded).expect("decode should succeed");
    assert_eq!(decoded, ledger);
    assert_eq!(decoded.encode_binary(), encoded);

    let v1 = decoded.villagers.get(&10).expect("villager 10 exists");
    assert_eq!(v1.record.profession, Some(Profession::Librarian));
    assert_eq!(v1.record.restock.used_today, 2);
    assert_eq!(v1.record.restock.last_slot, Some(1));

    let v2 = decoded.villagers.get(&20).expect("villager 20 exists");
    assert_eq!(v2.record.bed, Some([Coord::MIN, 64, Coord::MAX]));
}

#[test]
fn rejects_corrupted_headers_trailing_bytes_and_truncation() {
    let bytes = sample_ledger().encode_binary();

    let mut bad_magic = bytes.clone();
    bad_magic[0] ^= 0xff;
    assert_eq!(
        VillageLifeLedger::decode_binary(&bad_magic),
        Err(LifeCodecError::BadMagic)
    );

    let mut bad_ver = bytes.clone();
    bad_ver[4] = LIFE_LEDGER_VERSION + 1;
    assert_eq!(
        VillageLifeLedger::decode_binary(&bad_ver),
        Err(LifeCodecError::UnsupportedVersion(LIFE_LEDGER_VERSION + 1))
    );

    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(
        VillageLifeLedger::decode_binary(&trailing),
        Err(LifeCodecError::TrailingBytes(1))
    );

    let truncated = &bytes[..bytes.len() - 1];
    assert_eq!(
        VillageLifeLedger::decode_binary(truncated),
        Err(LifeCodecError::Truncated)
    );
}

#[test]
fn rejects_invalid_tags_and_unsorted_ids() {
    let mut ledger = VillageLifeLedger::new(1, VillageStyle::Meadow, None);
    let mut v = VillagerLifeEntry::new_adult(5);
    v.record.restock = RestockTracker {
        day: 1,
        used_today: 0,
        last_slot: Some(0),
    };
    ledger.upsert_villager(v);
    let inconsistent = ledger.encode_binary();
    assert_eq!(
        VillageLifeLedger::decode_binary(&inconsistent),
        Err(LifeCodecError::InvalidRestock {
            used_today: 0,
            last_slot: Some(0),
        })
    );

    let mut two = VillageLifeLedger::new(1, VillageStyle::Desert, None);
    two.upsert_villager(VillagerLifeEntry::new_adult(1));
    two.upsert_villager(VillagerLifeEntry::new_adult(2));
    let mut bytes = two.encode_binary();
    // 头部：4 magic + 1 ver + 8 village_id + 1 style + 1 opt_pos(0) + 1 opt_u64(0) + 4 count = 20
    // 第一个村民 id 在 [20..28]，改成 99 以破坏严格递增约束。
    bytes[20..28].copy_from_slice(&99u64.to_le_bytes());
    assert_eq!(
        VillageLifeLedger::decode_binary(&bytes),
        Err(LifeCodecError::UnsortedOrDuplicateId {
            field: "villagers",
            id: 2,
        })
    );
}

#[test]
fn breeding_cooldown_and_golem_spawn_rules_integrate_with_ledger() {
    let mut ledger = VillageLifeLedger::new(9, VillageStyle::Snowfield, Some([0, 64, 0]));
    let mut a = VillagerLifeEntry::new_adult(1);
    let mut b = VillagerLifeEntry::new_adult(2);
    let c = VillagerLifeEntry::new_adult(3);
    a.record.claim_bed([1, 64, 0]);
    b.record.claim_bed([2, 64, 0]);
    a.record.food_points = BREED_FOOD_THRESHOLD * 2;
    b.record.food_points = BREED_FOOD_THRESHOLD * 2;
    ledger.upsert_villager(a);
    ledger.upsert_villager(b);
    ledger.upsert_villager(c);

    assert_eq!(ledger.claimed_bed_count(), 2);
    assert_eq!(ledger.spare_bed_count(3), 1);

    let now = 10_000;
    assert!(ledger.can_spawn_iron_golem(now, true, false, false));
    ledger.last_iron_golem_spawn_ms = Some(now);
    assert!(!ledger.can_spawn_iron_golem(now + IRON_GOLEM_COOLDOWN_MS - 1, true, false, false));
    assert!(ledger.can_spawn_iron_golem(now + IRON_GOLEM_COOLDOWN_MS, true, false, false));

    let child = ledger.try_breed_pair(1, 2, 3, 4, now, DEFAULT_BREED_COOLDOWN_MS);
    assert_eq!(child, Some(4));
    assert!(ledger.villagers.get(&4).expect("child").record.is_child);

    // 冷却期内不能再次繁殖。
    assert_eq!(
        ledger.try_breed_pair(1, 2, 5, 5, now + 1_000, DEFAULT_BREED_COOLDOWN_MS),
        None
    );
    // 冷却结束后可再次繁殖。
    assert_eq!(
        ledger.try_breed_pair(
            1,
            2,
            5,
            5,
            now + DEFAULT_BREED_COOLDOWN_MS,
            DEFAULT_BREED_COOLDOWN_MS
        ),
        Some(5)
    );
}
