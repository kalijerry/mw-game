use mw_vitals::tactical_totem::{
    try_trigger_totem, TotemBuffSpec, TotemHand, TotemOutcome, TOTEM_ABSORPTION_AMPLIFIER,
    TOTEM_ABSORPTION_DURATION_MS, TOTEM_FIRE_RES_AMPLIFIER, TOTEM_FIRE_RES_DURATION_MS,
    TOTEM_REGEN_AMPLIFIER, TOTEM_REGEN_DURATION_MS, TOTEM_REVIVE_HP,
};

fn expected_outcome(consumed_hand: TotemHand) -> TotemOutcome {
    TotemOutcome {
        consumed_hand,
        revive_hp: TOTEM_REVIVE_HP,
        clear_negative_statuses: true,
        buffs: [
            TotemBuffSpec {
                id: "regeneration",
                duration_ms: TOTEM_REGEN_DURATION_MS,
                amplifier: TOTEM_REGEN_AMPLIFIER,
            },
            TotemBuffSpec {
                id: "absorption",
                duration_ms: TOTEM_ABSORPTION_DURATION_MS,
                amplifier: TOTEM_ABSORPTION_AMPLIFIER,
            },
            TotemBuffSpec {
                id: "fire_resistance",
                duration_ms: TOTEM_FIRE_RES_DURATION_MS,
                amplifier: TOTEM_FIRE_RES_AMPLIFIER,
            },
        ],
        play_trigger_effect: true,
    }
}

#[test]
fn fatal_damage_triggers_revival_with_baseline_hp() {
    let exact_lethal = try_trigger_totem(12, 12, true, false, true);
    assert_eq!(exact_lethal, Some(expected_outcome(TotemHand::Main)));

    let overkill = try_trigger_totem(20, 99, true, false, true);
    assert_eq!(overkill, Some(expected_outcome(TotemHand::Main)));

    let max_damage = try_trigger_totem(1, u32::MAX, false, true, true);
    assert_eq!(max_damage, Some(expected_outcome(TotemHand::Off)));
}

#[test]
fn non_fatal_damage_or_dead_state_never_triggers() {
    assert_eq!(try_trigger_totem(20, 0, true, true, true), None);
    assert_eq!(try_trigger_totem(20, 1, true, true, true), None);
    assert_eq!(try_trigger_totem(20, 19, true, true, true), None);
    assert_eq!(try_trigger_totem(1, 0, true, true, true), None);

    // 已经死亡时不再触发免死保护。
    assert_eq!(try_trigger_totem(0, 0, true, true, true), None);
    assert_eq!(try_trigger_totem(0, 1, true, true, true), None);
    assert_eq!(try_trigger_totem(0, u32::MAX, true, true, true), None);
}

#[test]
fn main_hand_takes_priority_over_off_hand() {
    let both = try_trigger_totem(10, 10, true, true, true).expect("双持图腾应触发");
    assert_eq!(both.consumed_hand, TotemHand::Main);

    let main_only = try_trigger_totem(10, 15, true, false, true).expect("主手图腾应触发");
    assert_eq!(main_only.consumed_hand, TotemHand::Main);

    let off_only = try_trigger_totem(10, 15, false, true, true).expect("副手图腾应触发");
    assert_eq!(off_only.consumed_hand, TotemHand::Off);

    assert_eq!(try_trigger_totem(10, 15, false, false, true), None);
}

#[test]
fn unexemptable_damage_bypasses_totem_in_both_hands() {
    assert_eq!(try_trigger_totem(20, 20, true, true, false), None);
    assert_eq!(try_trigger_totem(20, 100, true, false, false), None);
    assert_eq!(try_trigger_totem(1, u32::MAX, false, true, false), None);
    assert_eq!(try_trigger_totem(10, 5, true, true, false), None);
}

#[test]
fn buff_manifest_and_constants_are_deterministic() {
    assert_eq!(TOTEM_REVIVE_HP, 1);
    assert_eq!(TOTEM_REGEN_DURATION_MS, 45_000);
    assert_eq!(TOTEM_REGEN_AMPLIFIER, 2);
    assert_eq!(TOTEM_ABSORPTION_DURATION_MS, 5_000);
    assert_eq!(TOTEM_ABSORPTION_AMPLIFIER, 2);
    assert_eq!(TOTEM_FIRE_RES_DURATION_MS, 40_000);
    assert_eq!(TOTEM_FIRE_RES_AMPLIFIER, 1);

    let first = try_trigger_totem(8, 20, true, true, true).expect("首次调用应触发");
    let second = try_trigger_totem(8, 20, true, true, true).expect("相同输入应得出相同结果");
    assert_eq!(first, second);
    assert_eq!(first.revive_hp, 1);
    assert!(first.clear_negative_statuses);
    assert!(first.play_trigger_effect);

    let ids: [&str; 3] = first.buffs.map(|b| b.id);
    assert_eq!(ids, ["regeneration", "absorption", "fire_resistance"]);
    assert_eq!(first.buffs[0].duration_ms, 45_000);
    assert_eq!(first.buffs[0].amplifier, 2);
    assert_eq!(first.buffs[1].duration_ms, 5_000);
    assert_eq!(first.buffs[1].amplifier, 2);
    assert_eq!(first.buffs[2].duration_ms, 40_000);
    assert_eq!(first.buffs[2].amplifier, 1);
}

#[test]
fn second_fatal_hit_does_not_retrigger_after_consumption() {
    let mut main_has_totem = true;
    let off_has_totem = false;
    let mut hp = 15_u32;

    // 第一次非致命伤不触发也不消耗图腾。
    assert_eq!(
        try_trigger_totem(hp, 10, main_has_totem, off_has_totem, true),
        None
    );
    hp -= 10;
    assert_eq!(hp, 5);
    assert!(main_has_totem);

    // 第一次致命伤触发并消耗主手图腾。
    let first = try_trigger_totem(hp, 5, main_has_totem, off_has_totem, true)
        .expect("持有主手图腾时首次致命伤应触发");
    assert_eq!(first.consumed_hand, TotemHand::Main);
    main_has_totem = false;
    hp = first.revive_hp;
    assert_eq!(hp, TOTEM_REVIVE_HP);

    // 消耗后再次受到致命伤不再误触发。
    assert_eq!(
        try_trigger_totem(hp, 1, main_has_totem, off_has_totem, true),
        None
    );
}

#[test]
fn dual_totems_consume_main_then_off_then_stop() {
    let mut main_has_totem = true;
    let mut off_has_totem = true;
    let mut hp = 6_u32;

    let first = try_trigger_totem(hp, 6, main_has_totem, off_has_totem, true)
        .expect("首次致命伤应消耗主手");
    assert_eq!(first.consumed_hand, TotemHand::Main);
    main_has_totem = false;
    hp = first.revive_hp;

    let second = try_trigger_totem(hp, 3, main_has_totem, off_has_totem, true)
        .expect("主手消耗后二次致命伤应消耗副手");
    assert_eq!(second.consumed_hand, TotemHand::Off);
    off_has_totem = false;
    hp = second.revive_hp;

    assert_eq!(
        try_trigger_totem(hp, 1, main_has_totem, off_has_totem, true),
        None
    );
}
