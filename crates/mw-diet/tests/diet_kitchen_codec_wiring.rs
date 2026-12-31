//! `mw-diet` 厨房、增益、消耗、加工食品、药剂与存档编解码接线集成测试。

use mw_diet::*;
use std::collections::{BTreeMap, BTreeSet};

fn pos(x: mw_coord::Coord, y: mw_coord::Coord, z: mw_coord::Coord) -> Pos {
    Pos { x, y, z }
}
fn put_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend(v.to_le_bytes());
}
fn put_str(buf: &mut Vec<u8>, s: &str) {
    put_u32(buf, s.len() as u32);
    buf.extend(s.as_bytes());
}

#[test]
fn potion_and_preserve_timed_effect_table_wiring() {
    assert_eq!((POTIONS.len(), PRESERVED.len(), SPLASH_RADIUS), (22, 6, 8));
    const {
        assert!(PRESERVED_MS > POTION_MS * 2);
    }

    // 计时序号先药剂后加工食品，越界返回 None。
    for (idx, &(id, buffs)) in POTIONS.iter().enumerate() {
        let bare = id.strip_prefix("base:").unwrap();
        assert_eq!(potion_index(id), Some(idx));
        assert_eq!(potion_index(bare), Some(idx));
        assert_eq!(preserved_index(id), None);
        assert_eq!(timed_effect(idx), Some((id, buffs)));
        let ms = if bare.ends_with("_long") { 2 } else { 1 } * POTION_MS;
        assert_eq!(potion_ms(id), ms);
        assert_eq!(potion_ms(bare), ms);
        assert_eq!(is_splash(id), bare.ends_with("_splash"));
        assert_eq!(is_splash(bare), bare.ends_with("_splash"));
    }
    for (off, &(id, buffs)) in PRESERVED.iter().enumerate() {
        let idx = POTIONS.len() + off;
        let bare = id.strip_prefix("base:").unwrap();
        assert_eq!(preserved_index(id), Some(idx));
        assert_eq!(preserved_index(bare), Some(idx));
        assert_eq!(potion_index(id), None);
        assert_eq!(timed_effect(idx), Some((id, buffs)));
    }
    assert_eq!(timed_effect(POTIONS.len() + PRESERVED.len()), None);

    for s in ["", "_long", "_splash", "_strong"] {
        let k = format!("base:potion_light{s}");
        assert_eq!(potion_family(&k), "potion_light");
    }
    assert!(!is_splash("base:potion_unknown_splash"));
    assert_eq!(potion_index("base:potion_unknown"), None);
    assert_eq!(preserved_index("base:unknown_jerky"), None);

    let mut seen = BTreeSet::new();
    for &(id, ward) in &WARDS {
        let idx = potion_index(id).expect("ward potion must exist");
        assert_eq!(timed_effect(idx), Some((id, Buffs::default())));
        assert!(matches!(ward, Ward::Breath | Ward::Heat));
        assert!(seen.insert(id));
    }
    assert_eq!(seen.len(), WARDS.len());
}

#[test]
fn preserved_potion_and_diet_buffs_merge_conservation() {
    let mut n = Nutrients::new();
    n.vals = [80; 4];
    let mut v = Variety::default();
    for i in 0..12 {
        v.eat(&format!("dish_{i}"));
    }
    assert_eq!(v.tier(), 3);
    let none = DietRules {
        nutrients: false,
        variety: false,
    };
    let both = DietRules {
        nutrients: true,
        variety: true,
    };
    assert_eq!(combine(&none, &n, &v), Buffs::default());

    let diet = combine(&both, &n, &v);
    assert_eq!((diet.regen, diet.craft, diet.mine), (30, 15, 10));
    assert_eq!(
        (diet.move_speed, diet.melee, diet.fall_damage),
        (5, 10, -20)
    );

    let eff = |i: Option<usize>| timed_effect(i.unwrap()).unwrap().1;
    // regen 封顶 30，craft/mine 封顶 15，其余直接相加。
    let got = diet
        .merged(eff(potion_index("base:potion_hardy_strong")))
        .merged(eff(potion_index("base:potion_light_strong")))
        .merged(eff(preserved_index("base:smoked_meat")))
        .merged(eff(preserved_index("base:dried_mushroom")));
    assert_eq!((got.regen_percent(), got.craft, got.mine), (30, 15, 15));
    assert_eq!((got.move_speed, got.melee_percent()), (35, 20));
    assert_eq!(got.fall_damage, -50);
    assert_eq!((got.speed_factor(), got.mine_factor()), (1.35, 1.15));
    assert_eq!(got.fall_after(20), 10);
}

#[test]
fn activity_merge_scaling_and_exhaust_step_determinism() {
    let rates = ExhaustionRates::default();
    let mut act = Activity::default();
    assert!(act.is_empty());
    let a = Activity {
        sprint_mm: 2_000,
        jumps: 4,
        blocks_broken: 10,
        extra_micro: 50_000,
        ..Default::default()
    };
    let b = Activity {
        swim_mm: 5_000,
        sprint_jumps: 2,
        attacks: 3,
        damage_taken: 1,
        healed: 1,
        extra_micro: 25_000,
        ..Default::default()
    };
    act.merge(&a);
    act.merge(&b);
    let cost = act.cost_micro(&rates);
    assert!(!act.is_empty());
    assert_eq!(cost, a.cost_micro(&rates) + b.cost_micro(&rates));
    assert_eq!(act.cost_micro_scaled(&rates, 0), 0);
    assert_eq!(act.cost_micro_scaled(&rates, 100), cost);
    assert_eq!(act.cost_micro_scaled(&rates, 150), cost * 150 / 100);
    let huge = Activity {
        extra_micro: u32::MAX,
        healed: u32::MAX,
        ..Default::default()
    };
    assert!(huge.cost_micro_scaled(&rates, u32::MAX) > 0);

    let (mut hb, mut hf) = (Hunger::full(), Hunger::full());
    hb.exert(cost);
    hf.exert(cost / 5);
    hf.exert(cost - cost / 5);
    assert_eq!(hb, hf);
    let mut nb = Nutrients::new();
    nb.eat(6, &[Category::Grain, Category::Produce]);
    let mut nf = nb.clone();
    nb.tick(360_000);
    for dt in [120_000, 119_999, 1, 60_000, 60_000] {
        nf.tick(dt);
    }
    assert_eq!(nb, nf);

    let snap = hb;
    hb.exert(0);
    assert_eq!(hb, snap);
    hb.exert(u64::MAX);
    assert_eq!((hb.bar, hb.saturation, hb.exhaustion()), (0, 0, 0));
    hb.exert(u64::from(EXHAUSTION_STEP));
    assert_eq!((hb.bar, hb.saturation, hb.exhaustion()), (0, 0, 0));
}

#[test]
fn kitchen_layout_process_water_and_far_coord_round_trip() {
    let e = mw_coord::from_i64(mw_coord::HORIZONTAL_LIMIT - 16).unwrap();
    let (hub, p1, p2) = (pos(-e, 64, e), pos(-e + 1, 64, e), pos(-e + 2, 64, e));
    let mut cache = LayoutCache::new(hub, &[p1, p2]);
    let before = cache.get().clone();
    cache.set(p1, true);
    cache.set(pos(-e + 9, 64, e), false);
    assert_eq!(cache.get(), &before);

    let mut c1 = Cabinet::new(p1, 1);
    c1.slots[0] = Some(("base:raw_meat".into(), 3));
    c1.slots[1] = Some(("base:berry".into(), 2));
    let mut c2 = Cabinet::new(p2, 2);
    c2.reserved = true;
    c2.slots[0] = Some(("base:raw_meat".into(), 5));
    let mut k = Kitchen {
        cabinets: vec![c1, c2],
        water_micro: 500,
        processes: BTreeSet::from(["切".into(), "熏".into()]),
    };
    assert_eq!(Kitchen::decode(&k.encode()).unwrap(), k);

    let need = Need {
        items: vec![("base:raw_meat".into(), 2), ("base:berry".into(), 2)],
        processes: vec!["切".into(), "熏".into()],
        water_micro: 200,
    };
    let mut bag = BTreeMap::from([("base:raw_meat".into(), 1)]);
    let chosen = plan(&k, &bag, &need).unwrap();
    assert_eq!(classify(&Ok(chosen.clone())), Group::Can);

    let (sk, sb) = (k.clone(), bag.clone());
    let mut bad_item = chosen.clone();
    bad_item.takes[0].1 = "base:other".into();
    assert!(!try_apply(&mut k, &mut bag, &bad_item));
    assert_eq!((&k, &bag), (&sk, &sb));
    let mut bad_water = chosen.clone();
    bad_water.water_micro = 501;
    assert!(!try_apply(&mut k, &mut bag, &bad_water));
    assert_eq!((&k, &bag), (&sk, &sb));

    assert!(try_apply(&mut k, &mut bag, &chosen));
    assert_eq!((k.water_micro, bag["base:raw_meat"]), (300, 1));
    assert_eq!(k.cabinets[0].slots[0], Some(("base:raw_meat".into(), 1)));
    assert_eq!(k.cabinets[0].slots[1], None);
    assert_eq!(k.cabinets[1].slots[0], Some(("base:raw_meat".into(), 5)));
    assert_eq!(Kitchen::decode(&k.encode()).unwrap(), k);
}

#[test]
fn codec_round_trip_and_malformed_record_rejections() {
    for it in [Intensity::Relaxed, Intensity::Standard, Intensity::Strict] {
        let mut b = it.encode();
        assert_eq!(Intensity::decode(&b), Ok(it));
        b.push(0);
        assert!(Intensity::decode(&b).is_err());
    }
    assert!(Intensity::decode(&[1, 3]).is_err());
    assert!(Intensity::decode(&[2, 0]).is_err());
    for (n, v) in [(false, false), (false, true), (true, false), (true, true)] {
        let r = DietRules {
            nutrients: n,
            variety: v,
        };
        let mut b = r.encode();
        assert_eq!(DietRules::decode(&b), Ok(r));
        b.push(0);
        assert!(DietRules::decode(&b).is_err());
    }
    assert!(DietRules::decode(&[1, 2, 0]).is_err());
    assert!(DietRules::decode(&[1, 0, 2]).is_err());

    let mut buf = Vec::new();
    for (ver, bar, a, b) in [
        (1u8, MAX_FOOD + 1, 0u32, None),
        (1, 10, 240_000, None),
        (2, 5, 5 * MILLI + 1, Some(0)),
        (2, 5, 0, Some(EXHAUSTION_STEP)),
    ] {
        buf.clear();
        buf.extend([ver, bar]);
        put_u32(&mut buf, a);
        if let Some(exh) = b {
            put_u32(&mut buf, exh);
        }
        assert!(Hunger::decode(&buf).is_err());
    }
    for (v0, acc) in [(101u8, 0u32), (0, 120_000)] {
        buf.clear();
        buf.extend([1, v0, 0, 0, 0]);
        put_u32(&mut buf, acc);
        assert!(Nutrients::decode(&buf).is_err());
    }

    let hdr = |procs: &[&str], cabs: u32| {
        let mut out = vec![1, 0, 0, 0, 0];
        put_u32(&mut out, procs.len() as u32);
        procs.iter().for_each(|p| put_str(&mut out, p));
        put_u32(&mut out, cabs);
        out
    };
    assert!(Kitchen::decode(&hdr(&["煮", "煮"], 0)).is_err());
    assert!(Kitchen::decode(&hdr(&[], 33)).is_err());
    let bad_utf8 = [
        1, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 0xff, 0xfe, 0, 0, 0, 0,
    ];
    assert!(Kitchen::decode(&bad_utf8).is_err());
    let mut dup = hdr(&[], 2);
    for _ in 0..2 {
        mw_coord::put_fixed(&mut dup, [1, 0, 0]);
        dup.extend([1, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    let mut slots = hdr(&[], 1);
    mw_coord::put_fixed(&mut slots, [1, 0, 0]);
    slots.extend([1, 0, 0, 0, 0, 19, 0, 0, 0]);
    assert!(Kitchen::decode(&dup).is_err() && Kitchen::decode(&slots).is_err());
}
