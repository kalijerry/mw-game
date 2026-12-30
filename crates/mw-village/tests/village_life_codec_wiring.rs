use mw_coord::Coord;
use mw_village::village_life_codec::{
    GolemKind, GolemRecord, LifeCodecError, VillageLifeLedger, VillagerLifeEntry,
    DEFAULT_BREED_COOLDOWN_MS, MAX_GOLEMS_PER_LEDGER, MAX_VILLAGERS_PER_LEDGER,
};
use mw_village::village_styles::{VillageStyle, WorkstationKind};
use mw_village::villager_life::{
    choose_activity, day_phase, match_iron_golem_pattern, match_snow_golem_pattern, DayPhase,
    RestockTracker, VillagerActivity, BREED_FOOD_THRESHOLD, CARVED_GOURD_BLOCK, IRON_BLOCK_ID,
    IRON_GOLEM_COOLDOWN_MS, SNOW_BLOCK_ID,
};

const DAY_MS: u64 = 24_000;
const BASE_X: Coord = 4_000_000_000_000;
const BASE_Z: Coord = -4_000_000_000_000;

const fn at_hour(day: u64, hour: u64) -> u64 {
    day * DAY_MS + hour * (DAY_MS / 24)
}

fn golem(id: u64, kind: GolemKind, home: [Coord; 3], player_built: bool, hp: u16) -> GolemRecord {
    GolemRecord {
        id,
        kind,
        home,
        spawned_ms: 1_000,
        player_built,
        patrol_radius: 16,
        hp,
        last_engaged_ms: None,
    }
}

fn build_initial_ledger() -> VillageLifeLedger {
    let mut ledger = VillageLifeLedger::new(77, VillageStyle::Savanna, Some([BASE_X, 64, BASE_Z]));
    let stations = [
        WorkstationKind::Composter,
        WorkstationKind::BlastFurnace,
        WorkstationKind::Lectern,
    ];
    for (idx, ws) in stations.into_iter().enumerate() {
        let (id, off) = (idx as u64 + 1, idx as Coord);
        let mut e = VillagerLifeEntry::new_adult(id);
        e.record.claim_bed([BASE_X + off, 64, BASE_Z + 1]);
        assert!(e
            .record
            .claim_workstation([BASE_X + off, 64, BASE_Z + 4], ws));
        e.record.food_points = BREED_FOOD_THRESHOLD * 3;
        if id == 2 {
            e.record.xp = 15;
        }
        ledger.upsert_villager(e);
    }
    ledger
}

fn step_village(
    ledger: &mut VillageLifeLedger,
    sim_ms: u64,
    threat: bool,
    total_beds: u32,
    next_child: &mut u64,
    next_golem: &mut u64,
) -> (VillagerActivity, bool, bool) {
    let phase = day_phase(sim_ms, DAY_MS);
    let act = choose_activity(phase, threat);
    let day = sim_ms / DAY_MS;
    let mut restocked = false;
    for e in ledger.villagers.values_mut() {
        if act == VillagerActivity::Work && e.record.restock.try_restock(sim_ms, DAY_MS, true, phase)
        {
            restocked = true;
        }
        if act == VillagerActivity::Gather {
            e.last_gather_day = Some(day);
        }
        if act == VillagerActivity::Sleep {
            e.last_sleep_day = Some(day);
        }
    }
    let (gathering, nearby) = (act == VillagerActivity::Gather, !ledger.golems.is_empty());
    let mut spawned = false;
    if ledger.can_spawn_iron_golem(sim_ms, threat, gathering, nearby) {
        let mut g = golem(*next_golem, GolemKind::Iron, [BASE_X, 64, BASE_Z], false, 100);
        g.spawned_ms = sim_ms;
        *next_golem += 1;
        ledger.last_iron_golem_spawn_ms = Some(sim_ms);
        ledger.upsert_golem(g);
        spawned = true;
    }
    if threat {
        if let Some(g) = ledger.golems.values_mut().next() {
            g.last_engaged_ms = Some(sim_ms);
            g.hp = g.hp.saturating_sub(10);
        }
    }
    let bred = phase == DayPhase::Gather
        && ledger
            .try_breed_pair(1, 3, total_beds, *next_child, sim_ms, DEFAULT_BREED_COOLDOWN_MS)
            .is_some();
    if bred {
        *next_child += 1;
    }
    (act, restocked, spawned)
}

#[test]
fn encode_decode_mid_lifecycle_matches_direct_advance() {
    let mut direct = build_initial_ledger();
    let (mut dc, mut dg) = (100, 500);
    // 阶段一：上午补货（同槽重复拒收）、午后聚会繁殖、受惊触发铁傀儡自然生成。
    assert_eq!(
        step_village(&mut direct, at_hour(0, 8), false, 6, &mut dc, &mut dg),
        (VillagerActivity::Work, true, false)
    );
    assert_eq!(
        step_village(&mut direct, at_hour(0, 9), false, 6, &mut dc, &mut dg),
        (VillagerActivity::Work, false, false)
    );
    let gather = step_village(&mut direct, at_hour(0, 12), false, 6, &mut dc, &mut dg);
    assert_eq!(gather.0, VillagerActivity::Gather);
    assert!(direct.villagers.contains_key(&100));
    assert_eq!(
        step_village(&mut direct, at_hour(0, 13), true, 6, &mut dc, &mut dg),
        (VillagerActivity::Flee, false, true)
    );

    // 生命周期中途编解码，随后与直接推进逐步比对状态与确定性字节流。
    let mut reloaded =
        VillageLifeLedger::decode_binary(&direct.encode_binary()).expect("mid-lifecycle decode");
    assert_eq!(reloaded, direct);
    let (mut rc, mut rg) = (dc, dg);
    for (ms, threat) in [
        (at_hour(0, 15), false),
        (at_hour(0, 22), false),
        (at_hour(1, 8), false),
        (at_hour(1, 12), false),
        (at_hour(1, 15), true),
        (at_hour(13, 12), false),
    ] {
        let a = step_village(&mut direct, ms, threat, 6, &mut dc, &mut dg);
        let b = step_village(&mut reloaded, ms, threat, 6, &mut rc, &mut rg);
        assert_eq!(b, a);
        assert_eq!(reloaded, direct);
        assert_eq!(reloaded.encode_binary(), direct.encode_binary());
    }
    assert_eq!((rc, rg), (dc, dg));
    assert!(reloaded.villagers.contains_key(&101));
    assert_eq!(reloaded.golems[&500].hp, 80);
    assert_eq!(reloaded.golems[&500].last_engaged_ms, Some(at_hour(1, 15)));

    let p = [BASE_X, 64, BASE_Z];
    assert!(!reloaded.villagers.get_mut(&2).unwrap().record.claim_workstation(p, WorkstationKind::Loom));
    assert!(reloaded.villagers.get_mut(&1).unwrap().record.claim_workstation(p, WorkstationKind::Loom));
    let last = reloaded.last_iron_golem_spawn_ms.expect("spawn time");
    reloaded.remove_golem(500);
    assert!(!reloaded.can_spawn_iron_golem(last + IRON_GOLEM_COOLDOWN_MS - 1, true, false, false));
    assert!(reloaded.can_spawn_iron_golem(last + IRON_GOLEM_COOLDOWN_MS, true, false, false));
}

#[test]
fn roundtrip_all_styles_workstations_and_extreme_64bit_coords() {
    let anchors: [[Coord; 3]; 6] = [
        [Coord::MIN + 10_000, -64, Coord::MAX - 10_000],
        [-3_000_000_000_000, 0, 3_000_000_000_000],
        [BASE_X, 128, BASE_Z],
        [Coord::MIN + 100, 320, Coord::MIN + 100],
        [Coord::MAX - 100, -32, Coord::MAX - 100],
        [0, 64, -9_000_000_000_000],
    ];
    for (si, style) in VillageStyle::ALL.into_iter().enumerate() {
        let a = anchors[si];
        let mut ledger = VillageLifeLedger::new(si as u64 + 1, style, Some(a));
        for (wi, ws) in WorkstationKind::ALL.into_iter().enumerate() {
            let mut e = VillagerLifeEntry::new_adult(wi as u64 + 1);
            e.record.claim_bed([a[0] + wi as Coord, a[1], a[2]]);
            assert!(e.record.claim_workstation([a[0], a[1], a[2] - wi as Coord], ws));
            e.record.restock = RestockTracker { day: 3, used_today: 1, last_slot: Some(0) };
            ledger.upsert_villager(e);
        }
        let iron_head = [a[0], a[1] + 2, a[2]];
        assert!(match_iron_golem_pattern(iron_head, |p| {
            if p == iron_head {
                Some(CARVED_GOURD_BLOCK)
            } else if (p[1] == a[1] + 1 && p[2] == a[2] && p[0].abs_diff(a[0]) <= 1) || p == a {
                Some(IRON_BLOCK_ID)
            } else {
                None
            }
        })
        .is_some());
        let snow_head = [a[0] + 2, a[1] + 2, a[2]];
        assert!(match_snow_golem_pattern(snow_head, |p| {
            if p == snow_head {
                Some(CARVED_GOURD_BLOCK)
            } else if p[0] == a[0] + 2 && p[2] == a[2] && (p[1] == a[1] || p[1] == a[1] + 1) {
                Some(SNOW_BLOCK_ID)
            } else {
                None
            }
        })
        .is_some());
        let mut g1 = golem(1, GolemKind::Iron, a, true, 100);
        g1.last_engaged_ms = Some(2_000);
        ledger.upsert_golem(g1);
        ledger.upsert_golem(golem(2, GolemKind::Snow, [a[0] + 2, a[1], a[2]], true, 40));
        assert_eq!(
            VillageLifeLedger::decode_binary(&ledger.encode_binary()).expect("decode"),
            ledger
        );
    }
}

#[test]
fn rejects_every_byte_truncation_and_trailing_bytes() {
    let bytes = build_initial_ledger().encode_binary();
    for cut in 0..bytes.len() {
        assert_eq!(
            VillageLifeLedger::decode_binary(&bytes[..cut]),
            Err(LifeCodecError::Truncated)
        );
    }
    for extra in [1usize, 3, 16] {
        let mut tail = bytes.clone();
        tail.extend(std::iter::repeat_n(0xab, extra));
        assert_eq!(
            VillageLifeLedger::decode_binary(&tail),
            Err(LifeCodecError::TrailingBytes(extra))
        );
    }
}

#[test]
fn rejects_corrupted_magic_version_and_invalid_fields() {
    let mut base = VillageLifeLedger::new(1, VillageStyle::Meadow, None);
    let mut v = VillagerLifeEntry::new_adult(10);
    v.record.profession = Some(WorkstationKind::Lectern.profession());
    base.upsert_villager(v);
    base.upsert_golem(golem(20, GolemKind::Iron, [-10, 64, 10], false, 100));
    let bytes = base.encode_binary();
    for idx in 0..4 {
        let mut bad = bytes.clone();
        bad[idx] ^= 0x01;
        assert_eq!(VillageLifeLedger::decode_binary(&bad), Err(LifeCodecError::BadMagic));
    }
    for ver in [0u8, u8::MAX] {
        let mut bad = bytes.clone();
        bad[4] = ver;
        assert_eq!(
            VillageLifeLedger::decode_binary(&bad),
            Err(LifeCodecError::UnsupportedVersion(ver))
        );
    }
    let tag = |field, value| LifeCodecError::InvalidTag { field, value };
    let cases: &[(usize, u8, LifeCodecError)] = &[
        (13, 99, tag("style", 99)),
        (14, 2, tag("bell_anchor", 2)),
        (15, 2, tag("last_iron_golem_spawn_ms", 2)),
        (28, 2, tag("is_child", 2)),
        (29, 2, tag("profession_opt", 2)),
        (30, 99, tag("profession", 99)),
        (35, 2, tag("bed", 2)),
        (36, 2, tag("workstation_opt", 2)),
        (49, 3, LifeCodecError::InvalidRestock { used_today: 3, last_slot: None }),
        (50, 3, tag("restock_slot", 3)),
        (66, 7, tag("golem_kind", 7)),
        (99, 2, tag("player_built", 2)),
    ];
    for &(off, val, err) in cases {
        let mut bad = bytes.clone();
        bad[off] = val;
        assert_eq!(VillageLifeLedger::decode_binary(&bad), Err(err), "offset {off}");
    }
    for (off, field, max) in [
        (16usize, "villagers", MAX_VILLAGERS_PER_LEDGER),
        (54, "golems", MAX_GOLEMS_PER_LEDGER),
    ] {
        let mut bad = bytes.clone();
        let count = (max + 1) as u32;
        bad[off..off + 4].copy_from_slice(&count.to_le_bytes());
        assert_eq!(
            VillageLifeLedger::decode_binary(&bad),
            Err(LifeCodecError::CountTooLarge { field, count, max })
        );
    }
    let mut two_g = VillageLifeLedger::new(1, VillageStyle::Desert, None);
    for id in [10u64, 20u64] {
        two_g.upsert_golem(golem(id, GolemKind::Snow, [0, 64, 0], true, 40));
    }
    let mut gb = two_g.encode_binary();
    gb[24..32].copy_from_slice(&20u64.to_le_bytes());
    assert_eq!(
        VillageLifeLedger::decode_binary(&gb),
        Err(LifeCodecError::UnsortedOrDuplicateId { field: "golems", id: 20 })
    );
}
