//! 从 `tools_powered_suit_later` 拆出：`medkit_needs_a_vial_and_power_and_cools_down_five_minutes`、`nano_vials_cap_at_three_in_the_pack`、`status_panel_lists_parts_and_warns_about_missing_relay` 等。

use super::*;

#[test]
fn medkit_needs_a_vial_and_power_and_cools_down_five_minutes() {
    assert_eq!(MEDKIT_COOLDOWN_MS, 300_000);
    let mut kit = Medkit::default();
    let mut cell = PowerCell::full(10_000);
    let mut vials = 2;
    assert_eq!(kit.use_once(1_000, &mut cell, &mut vials, 500), Ok(()));
    assert_eq!((vials, cell.charge), (1, 9_500));
    // 冷却到 301_000 毫秒
    assert_eq!(
        kit.use_once(100_000, &mut cell, &mut vials, 500),
        Err(MedkitError::Cooldown(201_000))
    );
    assert_eq!((vials, cell.charge), (1, 9_500), "冷却中不扣任何东西");
    assert_eq!(kit.use_once(301_000, &mut cell, &mut vials, 500), Ok(()));
    assert_eq!(vials, 0);
    assert_eq!(
        kit.use_once(700_000, &mut cell, &mut vials, 500),
        Err(MedkitError::NoVial)
    );
    let mut dry = PowerCell::empty(10_000);
    let mut v = 1;
    let mut fresh = Medkit::default();
    assert_eq!(
        fresh.use_once(0, &mut dry, &mut v, 500),
        Err(MedkitError::NoPower)
    );
    assert_eq!(v, 1);
    let e = entry("base:suit_medkit_t4");
    assert_eq!(e["fields"]["cooldown_s"], 300);
    assert_eq!(e["fields"]["uses_vials"], 1);
    assert_eq!(e["fields"]["vial_source"], "production_line");
    assert!(e["fields"]["power_cost"].is_null(), "耗电未给，不编");
}

#[test]
fn nano_vials_cap_at_three_in_the_pack() {
    assert_eq!(VIAL_CAP, 3);
    assert_eq!(add_vials(0, 2), (2, 0));
    assert_eq!(add_vials(2, 4), (3, 3));
    assert_eq!(add_vials(3, 1), (3, 1));
    let e = entry("base:nano_vial");
    assert_eq!(e["fields"]["carry_max"], 3);
    assert_eq!(e["fields"]["from_mob_drop"], false);
    assert_eq!(e["tier"], 4);
}

#[test]
fn status_panel_lists_parts_and_warns_about_missing_relay() {
    let parts = vec![
        PartStatus {
            name: "背包电池".into(),
            enabled: true,
            cell: PowerCell {
                charge: 90_000,
                capacity: 100_000,
            },
            is_shield: false,
        },
        PartStatus {
            name: "护盾胸甲".into(),
            enabled: false,
            cell: PowerCell {
                charge: 0,
                capacity: 500_000,
            },
            is_shield: true,
        },
    ];
    let lines = status_lines(&parts, false);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "背包电池：开，电量 90000/100000");
    assert_eq!(lines[1], "护盾胸甲：关，电量 0/500000");
    assert!(lines[2].contains("未连接"), "没有中继必须明确提示");
    let ok = status_lines(&parts, true);
    assert!(ok[2].contains("已连接"));
    // 没有护盾部件时不出现中继行
    assert_eq!(status_lines(&parts[..1], false).len(), 1);
    assert_eq!(
        entry("base:ui_suit_status")["fields"]["warn_when_shield_without_relay"],
        true
    );
}

#[test]
fn charge_dock_is_a_t2_block_with_unset_power_tier() {
    let e = entry("base:charge_dock");
    assert_eq!(e["kind"], "block");
    assert_eq!(e["tier"], 2);
    assert_eq!(e["fields"]["checks_input_face_power_tier"], true);
    assert!(
        e["fields"]["required_power_tier"].is_null(),
        "等级未给，不编"
    );
}
