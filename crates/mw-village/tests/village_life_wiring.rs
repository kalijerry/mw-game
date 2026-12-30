use std::collections::BTreeMap;

use mw_coord::Coord;
use mw_village::village_life_codec::{
    GolemKind, GolemRecord, VillageLifeLedger, VillagerLifeEntry, DEFAULT_BREED_COOLDOWN_MS,
};
use mw_village::village_styles::{VillageStyle, WorkstationKind};
use mw_village::villager_life::{
    choose_activity, day_phase, match_iron_golem_pattern, match_snow_golem_pattern,
    should_spawn_iron_golem, try_breed, DayPhase, GolemSpawnCtx, LifeRecord, VillagerActivity,
    BREED_FOOD_THRESHOLD, CARVED_GOURD_BLOCK, IRON_BLOCK_ID, IRON_GOLEM_COOLDOWN_MS, SNOW_BLOCK_ID,
};
use mw_village::{OfferBook, Profession, TradeError, VillageState, OFFERS_JSON};

const DAY_MS: u64 = 24_000;
const FAR_X: Coord = 7_500_000_000_000;
const FAR_Z: Coord = -7_500_000_000_000;

const fn at(day: u64, hour: u64) -> u64 {
    day * DAY_MS + hour * (DAY_MS / 24)
}

fn iron_golem(id: u64, home: [Coord; 3], spawned_ms: u64) -> GolemRecord {
    GolemRecord {
        id,
        kind: GolemKind::Iron,
        home,
        spawned_ms,
        player_built: false,
        patrol_radius: 16,
        hp: 100,
        last_engaged_ms: None,
    }
}

fn build_village_ledger(anchor: [Coord; 3]) -> VillageLifeLedger {
    let mut ledger = VillageLifeLedger::new(42, VillageStyle::Meadow, Some(anchor));
    let stations = [
        WorkstationKind::Composter,
        WorkstationKind::BlastFurnace,
        WorkstationKind::Lectern,
    ];
    for (idx, ws) in stations.into_iter().enumerate() {
        let (id, off) = (idx as u64 + 1, idx as Coord);
        let mut entry = VillagerLifeEntry::new_adult(id);
        let rec = &mut entry.record;
        rec.claim_bed([anchor[0] + off, anchor[1], anchor[2] + 1]);
        assert!(rec.claim_workstation([anchor[0] + off, anchor[1], anchor[2] + 3], ws));
        rec.food_points = BREED_FOOD_THRESHOLD * 2;
        ledger.upsert_villager(entry);
    }
    ledger
}

fn step_village(l: &mut VillageLifeLedger, ms: u64, threat: bool, beds: u32, ids: &mut (u64, u64)) {
    let phase = day_phase(ms, DAY_MS);
    let act = choose_activity(phase, threat);
    let day = ms / DAY_MS;
    let cd = DEFAULT_BREED_COOLDOWN_MS;
    if phase == DayPhase::Gather && l.try_breed_pair(1, 2, beds, ids.0, ms, cd).is_some() {
        ids.0 += 1;
    }
    for e in l.villagers.values_mut() {
        match act {
            VillagerActivity::Work => _ = e.record.restock.try_restock(ms, DAY_MS, true, phase),
            VillagerActivity::Gather => e.last_gather_day = Some(day),
            VillagerActivity::Sleep => e.last_sleep_day = Some(day),
            VillagerActivity::Roam | VillagerActivity::Flee => {}
        }
    }
    let gather = act == VillagerActivity::Gather;
    if l.can_spawn_iron_golem(ms, threat, gather, !l.golems.is_empty()) {
        l.upsert_golem(iron_golem(ids.1, l.bell_anchor.unwrap_or([0, 64, 0]), ms));
        l.last_iron_golem_spawn_ms = Some(ms);
        ids.1 += 1;
    }
    if threat {
        if let Some(g) = l.golems.values_mut().next() {
            (g.last_engaged_ms, g.hp) = (Some(ms), g.hp.saturating_sub(15));
        }
    }
}

#[test]
fn schedule_workstation_claim_and_trade_restock_wiring() {
    for hour in 0..24 {
        let phase = day_phase(at(0, hour), DAY_MS);
        let expected = match hour {
            6 => DayPhase::Wake,
            7..=11 | 14..=17 => DayPhase::Work,
            12..=13 => DayPhase::Gather,
            18..=19 => DayPhase::Idle,
            _ => DayPhase::Sleep,
        };
        assert_eq!(phase, expected, "hour {hour}");
        assert_eq!(choose_activity(phase, true), VillagerActivity::Flee);
    }
    assert_eq!(WorkstationKind::ALL.len(), Profession::ALL.len());
    for (ws, prof) in WorkstationKind::ALL.iter().zip(Profession::ALL.iter()) {
        assert_eq!(ws.profession(), *prof);
        assert_eq!(WorkstationKind::from_block_id(ws.block_id()), Some(*ws));
    }

    let mut v = LifeRecord::new_adult(10);
    v.claim_bed([FAR_X, 64, FAR_Z]);
    assert_eq!(v.bed, Some([FAR_X, 64, FAR_Z]));
    v.release_bed();
    assert_eq!(v.bed, None);
    assert!(v.claim_workstation([FAR_X + 2, 64, FAR_Z], WorkstationKind::Composter));
    v.release_workstation();
    assert_eq!(v.profession, None);
    assert!(v.claim_workstation([FAR_X + 4, 64, FAR_Z], WorkstationKind::Composter));
    v.xp = 4;
    assert!(!v.claim_workstation([FAR_X + 6, 64, FAR_Z], WorkstationKind::Lectern));
    v.release_workstation();
    assert_eq!(v.profession, Some(Profession::Farmer));

    // 每日两次补货：仅工作时段且位于工位允许，隔日重置。
    let rs = &mut v.restock;
    assert!(!rs.try_restock(at(0, 8), DAY_MS, false, DayPhase::Work));
    assert!(!rs.try_restock(at(0, 12), DAY_MS, true, DayPhase::Gather));
    assert!(rs.try_restock(at(0, 8), DAY_MS, true, DayPhase::Work));
    assert!(!rs.try_restock(at(0, 9), DAY_MS, true, DayPhase::Work));
    assert!(rs.try_restock(at(0, 15), DAY_MS, true, DayPhase::Work));
    assert!(!rs.try_restock(at(0, 16), DAY_MS, true, DayPhase::Work));
    assert!(rs.try_restock(at(1, 8), DAY_MS, true, DayPhase::Work));

    // 联动交易账本：槽位 0 售罄拒收，槽位 1 补货恢复可交易。
    let book = OfferBook::from_json(OFFERS_JSON).expect("valid offers");
    let mut state = VillageState::default();
    state.settle(10, [FAR_X, 64, FAR_Z]);
    let q = |s: &VillageState, o, n, slot, ms| s.quote_at(&book, 10, o, n, 0, 0, slot, ms);
    let sell = q(&state, "farmer_berry", 1, 0, at(0, 8)).unwrap();
    state.try_commit(&book, 10, &sell).unwrap();
    assert_eq!(state.coins, sell.coins);
    let poor = q(&state, "farmer_dried_berry", 6, 0, at(0, 8));
    assert!(matches!(poor, Err(TradeError::Poor { .. })));
    state.coins = 200;
    let exh = q(&state, "farmer_dried_berry", 6, 0, at(0, 8)).unwrap();
    state.try_commit(&book, 10, &exh).unwrap();
    let sold = q(&state, "farmer_dried_berry", 1, 0, at(0, 9));
    assert_eq!(sold, Err(TradeError::SoldOut { left: 0 }));
    let s1 = q(&state, "farmer_dried_berry", 1, 1, at(0, 15)).unwrap();
    state.try_commit(&book, 10, &s1).unwrap();
}

#[test]
fn rejects_illegal_trades_and_invalid_life_transitions() {
    let book = OfferBook::from_json(OFFERS_JSON).expect("valid offers");
    let mut state = VillageState::default();
    state.settle(1, [0, 64, 0]);
    state.coins = 100;
    let q = |s: &VillageState, id, o, n| s.quote_at(&book, id, o, n, 0, 0, 0, 0);
    assert_eq!(q(&state, 999, "farmer_berry", 1), Err(TradeError::Unknown));
    assert_eq!(q(&state, 1, "mason_cobble", 1), Err(TradeError::Unknown));
    assert_eq!(q(&state, 1, "farmer_berry", 0), Err(TradeError::Unknown));
    assert_eq!(
        q(&state, 1, "farmer_loam", 1),
        Err(TradeError::TierLocked { need: 2 })
    );
    assert_eq!(
        q(&state, 1, "farmer_hoe_iron", 1),
        Err(TradeError::TierLocked { need: 4 })
    );
    let buy = q(&state, 1, "farmer_dried_berry", 1).unwrap();
    state.coins = 0;
    let xp0 = state.member(1).unwrap().xp;
    assert_eq!(
        state.try_commit(&book, 1, &buy),
        Err(TradeError::Poor { need: buy.coins })
    );
    assert_eq!(state.member(1).unwrap().xp, xp0);

    let (mut a, mut b) = (LifeRecord::new_adult(1), LifeRecord::new_adult(2));
    (a.food_points, b.food_points) = (BREED_FOOD_THRESHOLD, BREED_FOOD_THRESHOLD);
    assert!(try_breed(&mut a, &mut b, 0, 3).is_none());
    b.food_points = BREED_FOOD_THRESHOLD - 1;
    assert!(try_breed(&mut a, &mut b, 1, 3).is_none());
    let mut child = LifeRecord::new_adult(4);
    (child.is_child, child.food_points) = (true, BREED_FOOD_THRESHOLD);
    assert!(!child.claim_workstation([0, 64, 0], WorkstationKind::Composter));
    assert!(try_breed(&mut a, &mut child, 1, 5).is_none());

    let mut ledger = build_village_ledger([FAR_X, 64, FAR_Z]);
    let cd = DEFAULT_BREED_COOLDOWN_MS;
    assert!(ledger.try_breed_pair(1, 2, 5, 1, at(0, 12), cd).is_none());
    assert!(ledger.try_breed_pair(1, 2, 5, 100, at(0, 12), cd).is_some());
    assert_eq!(
        ledger.villagers[&1].record.food_points,
        BREED_FOOD_THRESHOLD
    );
    assert!(ledger.villagers[&100].record.is_child);
    assert!(ledger.try_breed_pair(1, 2, 5, 101, at(0, 13), cd).is_none());

    let base = GolemSpawnCtx {
        villager_count: 3,
        has_claimed_beds: true,
        panicked: true,
        gathering: false,
        golem_nearby: false,
        now_ms: 60_000,
        last_spawn_ms: None,
    };
    let cd_ms = Some(60_000 - IRON_GOLEM_COOLDOWN_MS + 1);
    let mut bad = base;
    assert!(should_spawn_iron_golem(&base));
    bad.has_claimed_beds = false;
    assert!(!should_spawn_iron_golem(&bad));
    bad = GolemSpawnCtx {
        golem_nearby: true,
        ..base
    };
    assert!(!should_spawn_iron_golem(&bad));
    bad = GolemSpawnCtx {
        last_spawn_ms: cd_ms,
        ..base
    };
    assert!(!should_spawn_iron_golem(&bad));
    bad = GolemSpawnCtx {
        panicked: false,
        gathering: true,
        villager_count: 4,
        ..base
    };
    assert!(!should_spawn_iron_golem(&bad));
}

#[test]
fn step_size_independent_determinism_and_far_coord_patterns() {
    let events = [
        (at(0, 8), false),
        (at(0, 12), false),
        (at(0, 13), true),
        (at(0, 15), false),
        (at(0, 22), false),
        (at(1, 8), false),
        (at(14, 12), false),
    ];
    let (mut coarse, mut cids) = (build_village_ledger([FAR_X, 64, FAR_Z]), (200, 900));
    for (ms, threat) in events {
        step_village(&mut coarse, ms, threat, 8, &mut cids);
    }
    let (mut fine, mut fids) = (build_village_ledger([FAR_X, 64, FAR_Z]), (200, 900));
    for (ms, threat) in events {
        step_village(&mut fine, ms, threat, 8, &mut fids);
        step_village(&mut fine, ms + 1, false, 8, &mut fids);
        step_village(&mut fine, ms + 2, false, 8, &mut fids);
    }
    assert_eq!((coarse.clone(), cids), (fine.clone(), fids));
    let raw = coarse.encode_binary();
    assert_eq!(raw, fine.encode_binary());
    assert_eq!(
        VillageLifeLedger::decode_binary(&raw).expect("decode"),
        coarse
    );

    // 远坐标 64 位傀儡结构与极值防溢出。
    let h = [FAR_X, 66, FAR_Z];
    let iron = BTreeMap::from([
        (h, CARVED_GOURD_BLOCK),
        ([FAR_X, 65, FAR_Z], IRON_BLOCK_ID),
        ([FAR_X, 64, FAR_Z], IRON_BLOCK_ID),
        ([FAR_X - 1, 65, FAR_Z], IRON_BLOCK_ID),
        ([FAR_X + 1, 65, FAR_Z], IRON_BLOCK_ID),
    ]);
    let snow = BTreeMap::from([
        (h, CARVED_GOURD_BLOCK),
        ([FAR_X, 65, FAR_Z], SNOW_BLOCK_ID),
        ([FAR_X, 64, FAR_Z], SNOW_BLOCK_ID),
    ]);
    assert_eq!(
        match_iron_golem_pattern(h, |p| iron.get(&p).copied()).map(|b| b.len()),
        Some(5)
    );
    assert_eq!(
        match_snow_golem_pattern(h, |p| snow.get(&p).copied()).map(|b| b.len()),
        Some(3)
    );
    assert!(
        match_iron_golem_pattern([Coord::MIN, 0, Coord::MAX], |_| Some(IRON_BLOCK_ID)).is_none()
    );
    assert!(
        match_snow_golem_pattern([Coord::MAX, 1, Coord::MIN], |_| Some(CARVED_GOURD_BLOCK))
            .is_none()
    );
}
