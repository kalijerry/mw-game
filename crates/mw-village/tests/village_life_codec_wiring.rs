use mw_coord::Coord;
use mw_village::village_life_codec::{
    GolemKind as GK, GolemRecord, LifeCodecError as ErrC, VillageLifeLedger as Ledger,
    VillagerLifeEntry as Entry, DEFAULT_BREED_COOLDOWN_MS, MAX_GOLEMS_PER_LEDGER,
    MAX_VILLAGERS_PER_LEDGER,
};
use mw_village::village_styles::{VillageStyle, WorkstationKind as Ws};
use mw_village::villager_life::{
    choose_activity, day_phase, match_iron_golem_pattern, match_snow_golem_pattern, DayPhase,
    RestockTracker, VillagerActivity as Act, BREED_FOOD_THRESHOLD, CARVED_GOURD_BLOCK,
    IRON_BLOCK_ID, IRON_GOLEM_COOLDOWN_MS, SNOW_BLOCK_ID,
};

const DAY_MS: u64 = 24_000;
const BX: Coord = 4_000_000_000_000;
const BZ: Coord = -4_000_000_000_000;
const fn hr(d: u64, h: u64) -> u64 {
    d * DAY_MS + h * (DAY_MS / 24)
}
fn golem(id: u64, kind: GK, home: [Coord; 3], built: bool, hp: u16) -> GolemRecord {
    GolemRecord {
        id,
        kind,
        home,
        spawned_ms: 1_000,
        player_built: built,
        patrol_radius: 16,
        hp,
        last_engaged_ms: None,
    }
}
fn init_ledger() -> Ledger {
    let mut l = Ledger::new(77, VillageStyle::Savanna, Some([BX, 64, BZ]));
    for (i, ws) in [Ws::Composter, Ws::BlastFurnace, Ws::Lectern]
        .into_iter()
        .enumerate()
    {
        let (id, off) = (i as u64 + 1, i as Coord);
        let mut e = Entry::new_adult(id);
        e.record.claim_bed([BX + off, 64, BZ + 1]);
        assert!(e.record.claim_workstation([BX + off, 64, BZ + 4], ws));
        e.record.food_points = BREED_FOOD_THRESHOLD * 3;
        if id == 2 {
            e.record.xp = 15;
        }
        l.upsert_villager(e);
    }
    l
}
fn step(
    l: &mut Ledger,
    ms: u64,
    threat: bool,
    beds: u32,
    nc: &mut u64,
    ng: &mut u64,
) -> (Act, bool, bool) {
    let ph = day_phase(ms, DAY_MS);
    let act = choose_activity(ph, threat);
    let (day, mut restocked, mut spawned) = (ms / DAY_MS, false, false);
    for e in l.villagers.values_mut() {
        let r = &mut e.record.restock;
        if act == Act::Work && r.try_restock(ms, DAY_MS, true, ph) {
            restocked = true;
        }
        if act == Act::Gather {
            e.last_gather_day = Some(day);
        }
        if act == Act::Sleep {
            e.last_sleep_day = Some(day);
        }
    }
    let (gath, near) = (act == Act::Gather, !l.golems.is_empty());
    if l.can_spawn_iron_golem(ms, threat, gath, near) {
        let mut g = golem(*ng, GK::Iron, [BX, 64, BZ], false, 100);
        g.spawned_ms = ms;
        *ng += 1;
        l.last_iron_golem_spawn_ms = Some(ms);
        l.upsert_golem(g);
        spawned = true;
    }
    if threat {
        if let Some(g) = l.golems.values_mut().next() {
            g.last_engaged_ms = Some(ms);
            g.hp = g.hp.saturating_sub(10);
        }
    }
    let cd = DEFAULT_BREED_COOLDOWN_MS;
    if ph == DayPhase::Gather && l.try_breed_pair(1, 3, beds, *nc, ms, cd).is_some() {
        *nc += 1;
    }
    (act, restocked, spawned)
}

#[test]
fn encode_decode_mid_lifecycle_matches_direct_advance() {
    let (mut dir, mut dc, mut dg) = (init_ledger(), 100, 500);
    // 阶段一：上午补货（同槽重复拒收）、午后聚会繁殖、受惊触发铁傀儡自然生成。
    assert_eq!(
        step(&mut dir, hr(0, 8), false, 6, &mut dc, &mut dg),
        (Act::Work, true, false)
    );
    assert_eq!(
        step(&mut dir, hr(0, 9), false, 6, &mut dc, &mut dg),
        (Act::Work, false, false)
    );
    assert_eq!(
        step(&mut dir, hr(0, 12), false, 6, &mut dc, &mut dg).0,
        Act::Gather
    );
    assert!(dir.villagers.contains_key(&100));
    assert_eq!(
        step(&mut dir, hr(0, 13), true, 6, &mut dc, &mut dg),
        (Act::Flee, false, true)
    );

    // 生命周期中途编解码，随后与直接推进逐步比对状态与确定性字节流。
    let mut rel = Ledger::decode_binary(&dir.encode_binary()).expect("mid decode");
    assert_eq!(rel, dir);
    let (mut rc, mut rg) = (dc, dg);
    let steps = [
        (hr(0, 15), false),
        (hr(0, 22), false),
        (hr(1, 8), false),
        (hr(1, 12), false),
        (hr(1, 15), true),
        (hr(13, 12), false),
    ];
    for (ms, thr) in steps {
        let a = step(&mut dir, ms, thr, 6, &mut dc, &mut dg);
        let b = step(&mut rel, ms, thr, 6, &mut rc, &mut rg);
        assert_eq!(
            (b, &rel, rel.encode_binary()),
            (a, &dir, dir.encode_binary())
        );
    }
    assert_eq!(
        ((rc, rg), rel.villagers.contains_key(&101)),
        ((dc, dg), true)
    );
    assert_eq!(
        (rel.golems[&500].hp, rel.golems[&500].last_engaged_ms),
        (80, Some(hr(1, 15)))
    );

    let claim = |l: &mut Ledger, id, ws| {
        l.villagers
            .get_mut(&id)
            .unwrap()
            .record
            .claim_workstation([BX, 64, BZ], ws)
    };
    assert!(!claim(&mut rel, 2, Ws::Loom));
    assert!(claim(&mut rel, 1, Ws::Loom));
    let last = rel.last_iron_golem_spawn_ms.expect("spawn time");
    rel.remove_golem(500);
    assert!(!rel.can_spawn_iron_golem(last + IRON_GOLEM_COOLDOWN_MS - 1, true, false, false));
    assert!(rel.can_spawn_iron_golem(last + IRON_GOLEM_COOLDOWN_MS, true, false, false));
}

#[test]
fn roundtrip_all_styles_workstations_and_extreme_64bit_coords() {
    let anchors: [[Coord; 3]; 6] = [
        [Coord::MIN + 10_000, -64, Coord::MAX - 10_000],
        [-3_000_000_000_000, 0, 3_000_000_000_000],
        [BX, 128, BZ],
        [Coord::MIN + 100, 320, Coord::MIN + 100],
        [Coord::MAX - 100, -32, Coord::MAX - 100],
        [0, 64, -9_000_000_000_000],
    ];
    for (si, style) in VillageStyle::ALL.into_iter().enumerate() {
        let a = anchors[si];
        let mut l = Ledger::new(si as u64 + 1, style, Some(a));
        for (wi, ws) in Ws::ALL.into_iter().enumerate() {
            let mut e = Entry::new_adult(wi as u64 + 1);
            let r = &mut e.record;
            r.claim_bed([a[0] + wi as Coord, a[1], a[2]]);
            assert!(r.claim_workstation([a[0], a[1], a[2] - wi as Coord], ws));
            r.restock = RestockTracker {
                day: 3,
                used_today: 1,
                last_slot: Some(0),
            };
            l.upsert_villager(e);
        }
        let ih = [a[0], a[1] + 2, a[2]];
        let iron_ok = match_iron_golem_pattern(ih, |p| {
            let arm = p[1] == a[1] + 1 && p[2] == a[2] && p[0].abs_diff(a[0]) <= 1;
            if p == ih {
                Some(CARVED_GOURD_BLOCK)
            } else if arm || p == a {
                Some(IRON_BLOCK_ID)
            } else {
                None
            }
        });
        assert!(iron_ok.is_some());
        let sh = [a[0] + 2, a[1] + 2, a[2]];
        let snow_ok = match_snow_golem_pattern(sh, |p| {
            let body = p[0] == a[0] + 2 && p[2] == a[2] && (p[1] == a[1] || p[1] == a[1] + 1);
            if p == sh {
                Some(CARVED_GOURD_BLOCK)
            } else if body {
                Some(SNOW_BLOCK_ID)
            } else {
                None
            }
        });
        assert!(snow_ok.is_some());
        let mut g1 = golem(1, GK::Iron, a, true, 100);
        g1.last_engaged_ms = Some(2_000);
        l.upsert_golem(g1);
        l.upsert_golem(golem(2, GK::Snow, [a[0] + 2, a[1], a[2]], true, 40));
        assert_eq!(
            Ledger::decode_binary(&l.encode_binary()).expect("decode"),
            l
        );
    }
}

#[test]
fn rejects_every_byte_truncation_and_trailing_bytes() {
    let bytes = init_ledger().encode_binary();
    for cut in 0..bytes.len() {
        assert_eq!(Ledger::decode_binary(&bytes[..cut]), Err(ErrC::Truncated));
    }
    for extra in [1usize, 3, 16] {
        let mut tail = bytes.clone();
        tail.extend(std::iter::repeat_n(0xab, extra));
        assert_eq!(
            Ledger::decode_binary(&tail),
            Err(ErrC::TrailingBytes(extra))
        );
    }
}

#[test]
fn rejects_corrupted_magic_version_and_invalid_fields() {
    let mut base = Ledger::new(1, VillageStyle::Meadow, None);
    let mut v = Entry::new_adult(10);
    v.record.profession = Some(Ws::Lectern.profession());
    base.upsert_villager(v);
    base.upsert_golem(golem(20, GK::Iron, [-10, 64, 10], false, 100));
    let bytes = base.encode_binary();
    let tag = |field, value| ErrC::InvalidTag { field, value };
    let bad_at = |off: usize, val: u8, flip: bool| {
        let mut b = bytes.clone();
        b[off] = if flip { b[off] ^ val } else { val };
        Ledger::decode_binary(&b)
    };
    for idx in 0..4 {
        assert_eq!(bad_at(idx, 1, true), Err(ErrC::BadMagic));
    }
    for ver in [0u8, u8::MAX] {
        assert_eq!(bad_at(4, ver, false), Err(ErrC::UnsupportedVersion(ver)));
    }
    let bad_rs = ErrC::InvalidRestock {
        used_today: 3,
        last_slot: None,
    };
    let cases: &[(usize, u8, ErrC)] = &[
        (13, 99, tag("style", 99)),
        (14, 2, tag("bell_anchor", 2)),
        (15, 2, tag("last_iron_golem_spawn_ms", 2)),
        (28, 2, tag("is_child", 2)),
        (29, 2, tag("profession_opt", 2)),
        (30, 99, tag("profession", 99)),
        (35, 2, tag("bed", 2)),
        (36, 2, tag("workstation_opt", 2)),
        (49, 3, bad_rs),
        (50, 3, tag("restock_slot", 3)),
        (66, 7, tag("golem_kind", 7)),
        (99, 2, tag("player_built", 2)),
    ];
    for &(off, val, err) in cases {
        assert_eq!(bad_at(off, val, false), Err(err), "offset {off}");
    }
    for (off, field, max) in [
        (16usize, "villagers", MAX_VILLAGERS_PER_LEDGER),
        (54, "golems", MAX_GOLEMS_PER_LEDGER),
    ] {
        let (mut bad, count) = (bytes.clone(), (max + 1) as u32);
        bad[off..off + 4].copy_from_slice(&count.to_le_bytes());
        assert_eq!(
            Ledger::decode_binary(&bad),
            Err(ErrC::CountTooLarge { field, count, max })
        );
    }
    let mut two_g = Ledger::new(1, VillageStyle::Desert, None);
    for id in [10u64, 20u64] {
        two_g.upsert_golem(golem(id, GK::Snow, [0, 64, 0], true, 40));
    }
    let mut gb = two_g.encode_binary();
    gb[24..32].copy_from_slice(&20u64.to_le_bytes());
    let dup = ErrC::UnsortedOrDuplicateId {
        field: "golems",
        id: 20,
    };
    assert_eq!(Ledger::decode_binary(&gb), Err(dup));
}
