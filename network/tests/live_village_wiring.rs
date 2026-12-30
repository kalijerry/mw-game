//! `network` 侧验证 `mw_village` 多群系村庄、作息、繁殖、傀儡守护与账本同步契约。
//!
//! 无墙钟、无线程、无真实网络、无文件系统 I/O；全部世界坐标使用 64 位 [`Coord`]。

use mw_coord::Coord;
use mw_village::{
    day_window, village_layout as vl, village_life_codec as vlc, village_styles as vs,
    villager_life as life, walk_villager, Profession, VillageState, Walker, VILLAGER_STEP_MS,
};

const FAR: [Coord; 3] = [1_000_000_000_000, 128, -900_000_000_000];
const DAY_MS: u64 = 1_200_000;

#[test]
fn styles_and_workstations_biject_all_professions() {
    use vs::{BuildingKind, VillageStyle as S, WorkstationKind as W};
    assert_eq!(S::ALL.len(), 6);
    for (biome, exp) in [
        ("desert", S::Desert),
        ("badlands", S::Desert),
        ("savanna", S::Savanna),
        ("taiga", S::Taiga),
        ("tundra", S::Snowfield),
        ("autumn_grove", S::AutumnGrove),
        ("unknown", S::Meadow),
    ] {
        assert_eq!(S::from_biome(biome), exp);
    }
    for s in S::ALL {
        let p = s.palette();
        let keys = [
            p.wall, p.roof, p.floor, p.path, p.fence, p.pillar, p.light, p.crop,
        ];
        assert!(!s.id().is_empty() && !s.label_key().is_empty());
        assert!(keys.into_iter().all(|k| !k.is_empty()));
        assert_eq!(s.buildings(), &BuildingKind::ALL);
    }
    assert_eq!(W::ALL.len(), Profession::ALL.len());
    for (ws, prof) in W::ALL.into_iter().zip(Profession::ALL) {
        assert_eq!((ws.profession(), W::for_profession(prof)), (prof, ws));
        assert_eq!(W::from_block_id(ws.block_id()), Some(ws));
    }
    assert_eq!(W::from_block_id("decarver"), Some(W::Grindstone));
    assert_eq!(W::from_block_id("nonexistent"), None);
}

#[test]
fn layout_determinism_and_coord64_overflow_rejection() {
    use vl::{generate_layout as gen, validate_layout as val, LayoutError as E, VillageLayout};
    use vs::{BuildingKind, VillageStyle as S};
    for (i, s) in S::ALL.into_iter().enumerate() {
        let seed = 700 + i as u64;
        let a = gen(s, FAR, seed).expect("远坐标布局应成功");
        assert_eq!(a, gen(s, FAR, seed).unwrap());
        assert_eq!(a.center, FAR);
        assert!(a.plaza().is_some() && a.total_beds > 0 && a.total_workstations() > 0);
        val(&a).expect("生成结果应通过校验");
    }
    assert_eq!(
        gen(S::Meadow, [Coord::MAX, 64, 0], 1),
        Err(E::CoordinateOverflow)
    );
    assert_eq!(
        gen(S::Desert, [0, 64, Coord::MIN], 2),
        Err(E::CoordinateOverflow)
    );

    let base = gen(S::Taiga, FAR, 3).unwrap();
    assert_eq!(
        val(&VillageLayout {
            plots: vec![],
            ..base.clone()
        }),
        Err(E::EmptyLayout)
    );
    let plots = base
        .plots
        .iter()
        .copied()
        .filter(|p| p.kind != BuildingKind::BellPlaza)
        .collect();
    assert_eq!(
        val(&VillageLayout {
            plots,
            ..base.clone()
        }),
        Err(E::MissingPlaza)
    );
    let mut bad = base;
    bad.plots[1].bounds = bad.plots[0].bounds;
    assert!(matches!(
        val(&bad),
        Err(E::PlotOverlap { .. } | E::RoadOverlap { .. })
    ));
}

#[test]
fn schedule_workstation_lock_and_restock_quota() {
    use life::{choose_activity, day_phase, DayPhase as P, LifeRecord, VillagerActivity as A};
    use vs::WorkstationKind as W;
    let hr = |h: u64| h * (DAY_MS / 24);
    for (h, phase, act) in [
        (6, P::Wake, A::Roam),
        (9, P::Work, A::Work),
        (12, P::Gather, A::Gather),
        (18, P::Idle, A::Roam),
        (22, P::Sleep, A::Sleep),
    ] {
        assert_eq!(day_phase(hr(h), DAY_MS), phase);
        assert_eq!(
            (choose_activity(phase, false), choose_activity(phase, true)),
            (act, A::Flee)
        );
    }
    let mut child = LifeRecord::new_adult(1);
    child.is_child = true;
    assert!(!child.claim_workstation(FAR, W::Composter));

    let mut adult = LifeRecord::new_adult(2);
    assert!(adult.claim_workstation(FAR, W::Composter));
    adult.release_workstation();
    assert_eq!(adult.profession, None);
    assert!(adult.claim_workstation(FAR, W::Stonecutter));
    adult.xp = 1;
    assert!(!adult.claim_workstation(FAR, W::Lectern));
    assert!(adult.claim_workstation(FAR, W::Stonecutter));

    let r = &mut adult.restock;
    assert!(!r.try_restock(hr(9), DAY_MS, false, P::Work));
    assert!(!r.try_restock(hr(12), DAY_MS, true, P::Gather));
    assert!(r.try_restock(hr(9), DAY_MS, true, P::Work));
    assert!(!r.try_restock(hr(10), DAY_MS, true, P::Work));
    let pm = DAY_MS / 2 + hr(3);
    assert!(r.try_restock(pm, DAY_MS, true, P::Work));
    assert!(!r.try_restock(pm + 1_000, DAY_MS, true, P::Work));
    assert!(r.try_restock(DAY_MS + hr(9), DAY_MS, true, P::Work));
}

#[test]
fn breeding_and_golem_rules_at_far_coord64() {
    use life::{
        match_iron_golem_pattern as m_iron, match_snow_golem_pattern as m_snow,
        should_spawn_iron_golem as can_golem, GolemSpawnCtx as Ctx, BREED_FOOD_THRESHOLD as FOOD,
        CARVED_GOURD_BLOCK as GOURD, IRON_BLOCK_ID as IRON, IRON_GOLEM_COOLDOWN_MS as CD,
        SNOW_BLOCK_ID as SNOW,
    };
    use vlc::{VillageLifeLedger as Ledger, VillagerLifeEntry as Entry, DEFAULT_BREED_COOLDOWN_MS};
    let mut ledger = Ledger::new(7, vs::VillageStyle::Snowfield, Some(FAR));
    for (id, dx) in [(10, 0), (11, 2)] {
        let mut v = Entry::new_adult(id);
        v.record.claim_bed([FAR[0] + dx, FAR[1], FAR[2] + 2]);
        v.record.food_points = FOOD;
        ledger.upsert_villager(v);
    }
    let cd = DEFAULT_BREED_COOLDOWN_MS;
    assert_eq!(ledger.try_breed_pair(10, 10, 3, 20, 0, cd), None);
    assert_eq!(ledger.try_breed_pair(10, 11, 2, 20, 0, cd), None);
    assert_eq!(ledger.try_breed_pair(10, 11, 3, 20, 1_000, cd), Some(20));
    assert!(ledger.villagers[&20].record.is_child);
    assert_eq!(ledger.spare_bed_count(3), 1);
    assert_eq!(ledger.try_breed_pair(10, 11, 5, 20, 2_000, cd), None);

    let ctx = Ctx {
        villager_count: 3,
        has_claimed_beds: true,
        panicked: true,
        gathering: false,
        golem_nearby: false,
        now_ms: CD,
        last_spawn_ms: Some(0),
    };
    assert!(can_golem(&ctx));
    assert!(!can_golem(&Ctx {
        now_ms: CD - 1,
        ..ctx
    }));
    assert!(!can_golem(&Ctx {
        golem_nearby: true,
        ..ctx
    }));

    let h = [FAR[0], FAR[1] + 2, FAR[2]];
    let stem =
        |p: [Coord; 3]| p[0] == h[0] && p[2] == h[2] && (p[1] == h[1] - 1 || p[1] == h[1] - 2);
    let iron = |p: [Coord; 3]| {
        let arms = p[1] == h[1] - 1 && p[2] == h[2] && (p[0] == h[0] - 1 || p[0] == h[0] + 1);
        (p == h)
            .then_some(GOURD)
            .or((stem(p) || arms).then_some(IRON))
    };
    let snow = |p: [Coord; 3]| (p == h).then_some(GOURD).or(stem(p).then_some(SNOW));
    assert!(m_iron(h, iron).is_some() && m_iron([h[0], 1, h[2]], iron).is_none());
    assert!(m_snow(h, snow).is_some() && m_snow([h[0], Coord::MIN, h[2]], snow).is_none());
}

#[test]
fn life_ledger_binary_sync_and_invalid_payload_rejection() {
    use vlc::{
        GolemKind, GolemRecord, LifeCodecError as E, VillageLifeLedger as L,
        VillagerLifeEntry as Entry, DEFAULT_BREED_COOLDOWN_MS as CD, LIFE_LEDGER_MAGIC as MAGIC,
        LIFE_LEDGER_VERSION as VER, MAX_VILLAGERS_PER_LEDGER as MAX_V,
    };
    let mut ledger = L::new(42, vs::VillageStyle::AutumnGrove, Some(FAR));
    let mut v1 = Entry::new_adult(100);
    v1.record.claim_bed([FAR[0] + 4, FAR[1], FAR[2]]);
    v1.record.claim_workstation(
        [FAR[0] - 3, FAR[1], FAR[2] + 2],
        vs::WorkstationKind::SmithingTable,
    );
    v1.record.xp = 12;
    (v1.last_sleep_day, v1.last_gather_day) = (Some(3), Some(3));
    v1.start_breed_cooldown(10_000, CD);
    ledger.upsert_villager(v1);
    ledger.upsert_golem(GolemRecord {
        id: 500,
        kind: GolemKind::Iron,
        home: FAR,
        spawned_ms: 5_000,
        player_built: true,
        patrol_radius: 16,
        hp: 100,
        last_engaged_ms: Some(9_000),
    });

    let wire = ledger.encode_binary();
    assert_eq!(wire, ledger.encode_binary());
    assert_eq!(L::decode_binary(&wire), Ok(ledger));

    let mut bad_magic = wire.clone();
    bad_magic[0] ^= 0xFF;
    assert_eq!(L::decode_binary(&bad_magic), Err(E::BadMagic));
    let mut bad_ver = wire.clone();
    bad_ver[MAGIC.len()] = VER + 1;
    assert_eq!(
        L::decode_binary(&bad_ver),
        Err(E::UnsupportedVersion(VER + 1))
    );
    assert_eq!(L::decode_binary(&wire[..wire.len() - 1]), Err(E::Truncated));
    let mut trailing = wire.clone();
    trailing.push(0xAA);
    assert_eq!(L::decode_binary(&trailing), Err(E::TrailingBytes(1)));

    // header: 4 magic + 1 ver + 8 id + 1 style + 1+24 opt_bell + 1 opt_last = 40
    let mut too_many = wire;
    let over = MAX_V as u32 + 1;
    too_many[40..44].copy_from_slice(&over.to_le_bytes());
    let expected = E::CountTooLarge {
        field: "villagers",
        count: over,
        max: MAX_V,
    };
    assert_eq!(L::decode_binary(&too_many), Err(expected));
}

#[test]
fn walk_and_state_reconnect_are_deterministic_at_far_coord64() {
    let home = [FAR[0], 64, FAR[2]];
    let start = [
        home[0] * 1_000 + 4_500,
        home[1] * 1_000,
        home[2] * 1_000 + 500,
    ];
    let (solid, air) = (
        mw_behavior::Cell::whole(true, false),
        mw_behavior::Cell::whole(false, false),
    );
    let ground = |p: [Coord; 3]| Some(if p[1] < 64 { solid } else { air });
    let who = Walker { seed: 99, id: 7 };
    let (mut p1, mut y1, mut p2, mut y2) = (start, 0, start, 0);
    for step in 1..=20 {
        let now = step * VILLAGER_STEP_MS;
        (p1, y1) = walk_villager(who, home, now, VILLAGER_STEP_MS, p1, y1, &ground);
        (p2, y2) = walk_villager(who, home, now, VILLAGER_STEP_MS, p2, y2, &ground);
        assert_eq!((p1, y1), (p2, y2));
    }
    let mut state = VillageState::default();
    state.settle(7, home);
    state.coins = 15;
    let restored = VillageState::decode(&state.encode()).expect("状态重连解码应成功");
    assert_eq!(
        (restored.coins, restored.member(7).map(|m| m.home)),
        (15, Some(home))
    );
    assert_eq!(day_window(DAY_MS + 100, DAY_MS), (1, 0));
}
