//! 动力服供电槽前置约束、饰品槽与便携装备跨模块契约测试。

use mw_coord::Coord;
use mw_gear::field_gear::{self, BATTERY, DRILL, MEDKIT, SUIT};
use mw_gear::tools_accessory_slots::{
    drawback, trinket, EquipError, Loadout, SlotError, SlotKind, Trinket, CLASS_BREATH, CLASS_DIG,
    CLASS_FALL, CLASS_FIRE, CLASS_JUMP, CLASS_NOURISH, CLASS_PULL, CLASS_REACH, CLASS_SHIELD,
    CLASS_SPEED, CLASS_TREAD,
};
use mw_gear::tools_powered_suit_later::{
    add_vials, distribute, shield_absorb, slot_of, status_lines, thrust, DrillMode, Medkit,
    MedkitError, PowerCell, SuitError, SuitSlot, ThrusterMode, BATTERY_T2_CAPACITY,
    HOVER_LOCK_PER_S, MEDKIT_COOLDOWN_MS, SHIELD_CAPACITY, THRUSTER_CAPACITY, VIAL_CAP,
};

fn equip(l: &mut Loadout, id: &str) -> Result<(), EquipError> {
    l.equip(trinket(id).unwrap())
}

#[test]
fn suit_constants_align_with_powered_suit_slots() {
    assert_eq!(
        slot_of(&format!("base:{SUIT}")),
        Some(SuitSlot::ShieldChest)
    );
    assert_eq!(slot_of(&format!("base:{BATTERY}")), Some(SuitSlot::Battery));
    assert_eq!(slot_of(&format!("base:{DRILL}")), Some(SuitSlot::Drill));
    // 急救模块不占 SuitSlot 四槽枚举。
    assert_eq!(slot_of(&format!("base:{MEDKIT}")), None);
}

#[test]
fn field_gear_requires_battery_before_drill_or_medkit() {
    assert!(field_gear::accepts(&[], BATTERY));
    assert!(!field_gear::accepts(&[], DRILL));
    assert!(!field_gear::accepts(&[], MEDKIT));

    // 即使切片里已出现采掘槽，缺少电池时仍不能装急救槽或重复装采掘槽。
    assert!(!field_gear::accepts(&[DRILL], DRILL));
    assert!(!field_gear::accepts(&[DRILL], MEDKIT));
    assert!(field_gear::accepts(&[DRILL], BATTERY));

    // 接上电池后，采掘槽与急救槽按任意顺序均可安装。
    assert!(field_gear::accepts(&[BATTERY], DRILL));
    assert!(field_gear::accepts(&[BATTERY], MEDKIT));
    assert!(field_gear::accepts(&[BATTERY, DRILL], MEDKIT));
    assert!(field_gear::accepts(&[BATTERY, MEDKIT], DRILL));
}

#[test]
fn field_gear_rejects_duplicates_and_unknown_parts() {
    for part in [BATTERY, DRILL, MEDKIT] {
        assert!(!field_gear::accepts(&[BATTERY, DRILL, MEDKIT], part));
    }
    assert!(!field_gear::accepts(&[BATTERY], BATTERY));

    for part in [
        "",
        SUIT,
        "suit_thruster_t3",
        "suit_battery_t2",
        "base:suit_battery_t3",
        "unknown_part",
    ] {
        assert!(!field_gear::accepts(&[], part));
        assert!(!field_gear::accepts(&[BATTERY], part));
    }
}

#[test]
fn slot_kind_table_capacities_and_parse_errors() {
    assert_eq!(SlotKind::ALL.len(), 5);
    for kind in SlotKind::ALL {
        assert_eq!(SlotKind::parse(kind.key()), Ok(kind));
        assert_eq!(kind.capacity(), if kind == SlotKind::Ring { 2 } else { 1 });
    }
    for bad in ["", "Ring", "HEAD", "wrist", "back"] {
        assert_eq!(SlotKind::parse(bad), Err(SlotError(bad.to_owned())));
    }
}

#[test]
fn built_in_gear_bypasses_slots_and_participates_in_effective_rules() {
    let mut l = Loadout::default();
    assert_eq!(
        (l.fire_resist(), l.jump_scale(), l.sure_footed()),
        (0, 1000, false)
    );

    for (id, class, value) in [
        ("base:built_in_fire", CLASS_FIRE, 40),
        ("base:built_in_jump", CLASS_JUMP, 25),
        ("base:built_in_tread", CLASS_TREAD, 1),
        ("base:built_in_dig_15", CLASS_DIG, 15),
    ] {
        l.build_in(Trinket {
            id: id.to_owned(),
            slot: SlotKind::Belt,
            class: class.to_owned(),
            value,
        });
    }

    // 腰带槽仍为空，可正常佩戴疾行腰带。
    equip(&mut l, "base:trinket_swift_belt_1").unwrap();
    assert_eq!(
        (l.fire_resist(), l.jump_scale(), l.sure_footed()),
        (40, 1250, true)
    );
    assert_eq!(l.effective(CLASS_DIG), Some(15));

    // 戴上更高挖掘加成的手套后，内置低值项进入 covered 且不可 unequip。
    equip(&mut l, "base:work_gloves_t3").unwrap();
    assert_eq!(l.effective(CLASS_DIG), Some(30));
    assert_eq!(l.covered(), vec!["base:built_in_dig_15".to_owned()]);
    assert!(!l.unequip("base:built_in_dig_15"));
}

#[test]
fn same_value_trinkets_keep_first_worn_and_roundtrip_order() {
    let mut l = Loadout::default();
    equip(&mut l, "base:work_gloves_t1").unwrap();
    equip(&mut l, "base:trinket_miner_ring_1").unwrap();
    assert_eq!(l.effective(CLASS_DIG), Some(10));
    assert_eq!(l.covered(), vec!["base:trinket_miner_ring_1".to_owned()]);
    assert_eq!(equip(&mut l, "base:work_gloves_t2"), Err(EquipError::Full));

    let mut restored = Loadout::default();
    for item in l.worn() {
        restored.equip(item.clone()).unwrap();
    }
    assert_eq!(restored, l);
    assert_eq!(restored.covered(), l.covered());
    assert_eq!(restored.speed(1000), 970);
}

#[test]
fn magic_charms_and_large_coord_pull_boundaries() {
    let mut l = Loadout::default();
    assert!(!l.shielded() && !l.nourished());
    assert_eq!((l.reach_bonus(), l.pull_radius()), (0, 0));

    equip(&mut l, "base:charm_shield").unwrap();
    assert!(l.shielded());
    assert_eq!(equip(&mut l, "base:charm_nourish"), Err(EquipError::Full));

    assert!(l.unequip("base:charm_shield"));
    equip(&mut l, "base:charm_nourish").unwrap();
    assert!(!l.shielded() && l.nourished());

    assert!(l.unequip("base:charm_nourish"));
    equip(&mut l, "base:charm_reach").unwrap();
    assert_eq!(l.reach_bonus(), 2);

    assert!(l.unequip("base:charm_reach"));
    equip(&mut l, "base:charm_magnet").unwrap();
    assert_eq!(l.pull_radius(), 3);

    // 远坐标下仍按 64 位 Coord 精确判定球形吸取边界。
    let o: (Coord, Coord, Coord) = (1_000_000_000_000, -500_000_000_000, 2_000_000_000_000);
    let drops = [
        (o.0 + 3, o.1, o.2),
        (o.0 + 2, o.1 + 2, o.2 + 1),
        (o.0 + 3, o.1 + 1, o.2),
        (o.0, o.1, o.2 - 3),
    ];
    assert_eq!(l.pulled(o, &drops), vec![0, 1, 3]);
    assert_eq!(l.effective(CLASS_PULL), Some(3));
    assert_eq!(l.effective(CLASS_REACH), None);
    assert_eq!(l.effective(CLASS_SHIELD), None);
    assert_eq!(l.effective(CLASS_NOURISH), None);
}

#[test]
fn breath_saturation_and_drawback_table_boundaries() {
    let mut l = Loadout::default();
    equip(&mut l, "base:module_gill").unwrap();
    assert_eq!(l.effective(CLASS_BREATH), Some(300));
    assert_eq!(l.breath_ms(u32::MAX), u32::MAX);

    for (lv, dig_p, fall_p, spd_p) in [(1, 3, 10, 3), (2, 5, 15, 5), (3, 8, 20, 8)] {
        assert_eq!(
            drawback(&format!("base:trinket_magnet_ring_{lv}")),
            Some((CLASS_DIG, dig_p))
        );
        assert_eq!(
            drawback(&format!("base:trinket_swift_belt_{lv}")),
            Some((CLASS_FALL, fall_p))
        );
        assert_eq!(
            drawback(&format!("base:trinket_miner_ring_{lv}")),
            Some((CLASS_SPEED, spd_p))
        );
    }
    for id in [
        "base:trinket_magnet_ring_4",
        "base:trinket_magnet_ring_0",
        "base:trinket_night_visor",
        "base:work_gloves_t3",
        "base:charm_nourish",
    ] {
        assert_eq!(drawback(id), None, "不应有代价: {id}");
    }
}

#[test]
fn powered_suit_medkit_and_power_boundaries() {
    let mut kit = Medkit::default();
    let mut cell = PowerCell::full(1_000);
    let mut vials = 2;

    assert_eq!(kit.use_once(500, &mut cell, &mut vials, 300), Ok(()));
    let saved = kit.ready_at_ms();
    assert_eq!(saved, 500 + MEDKIT_COOLDOWN_MS);

    let mut restored = Medkit::from_ready_at_ms(saved);
    assert_eq!(
        restored.use_once(saved - 1, &mut cell, &mut vials, 300),
        Err(MedkitError::Cooldown(1))
    );
    assert_eq!((vials, cell.charge), (1, 700));
    assert_eq!(restored.use_once(saved, &mut cell, &mut vials, 300), Ok(()));
    assert_eq!((vials, cell.charge), (0, 400));
    assert_eq!(add_vials(VIAL_CAP, 0), (VIAL_CAP, 0));
    assert_eq!(add_vials(1, 2), (VIAL_CAP, 0));

    let mut source = PowerCell::full(BATTERY_T2_CAPACITY);
    assert_eq!(distribute(&mut source, 200, &mut [], 10), 0);
    let mut target = [PowerCell::empty(500)];
    assert_eq!(distribute(&mut source, 0, &mut target, 10), 0);
    assert_eq!(distribute(&mut source, 200, &mut target, 0), 0);
    assert_eq!(source.charge, BATTERY_T2_CAPACITY);
    assert_eq!((target[0].fill(800), target[0].fill(10)), (500, 0));
    assert!(!target[0].draw(501) && target[0].charge == 500);

    let mut thruster = PowerCell {
        charge: HOVER_LOCK_PER_S + 19,
        capacity: THRUSTER_CAPACITY,
    };
    let noop = thrust(&mut thruster, ThrusterMode::HoverLock, 0);
    assert_eq!((noop.powered_secs, noop.used, noop.depleted), (0, 0, false));
    let part = thrust(&mut thruster, ThrusterMode::HoverLock, 2);
    assert_eq!(
        (part.powered_secs, part.used, part.depleted),
        (1, HOVER_LOCK_PER_S, true)
    );
    assert_eq!(thruster.charge, 19);

    let mut shield = PowerCell::full(SHIELD_CAPACITY);
    let zero = shield_absorb(&mut shield, true, 0).unwrap();
    assert_eq!((zero.blocked, zero.passed), (0, 0));
    assert_eq!(
        shield_absorb(&mut shield, false, 0),
        Err(SuitError::NoShieldRelay)
    );
    assert!(status_lines(&[], false).is_empty());

    for tier in 0..=3 {
        assert!(!DrillMode::Precise.available(tier) && DrillMode::Area.available(tier));
    }
    assert!(DrillMode::Precise.available(4) && DrillMode::Precise.available(5));
}
