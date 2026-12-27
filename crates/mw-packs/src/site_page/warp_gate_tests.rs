use super::super::SiteValue;
use super::*;
use mw_mod_endgame_site::{Aids, Berth, SectorGrade as Grade, SectorKind};

/// 北面三段试过，东面承力段在试、差两秒退步。
fn reading() -> WarpGateReading {
    let mut ring = Ring::default();
    ring.grades[..4].copy_from_slice(&[
        Some(Grade::High),
        Some(Grade::Mid),
        Some(Grade::Low),
        Some(Grade::Mid),
    ]);
    ring.passed = 0b0111;
    ring.berths[1] = Some(Berth {
        pos: 3,
        testing: true,
        at_ms: 5_000,
        lapse_ms: 1_200,
    });
    WarpGateReading {
        ring,
        demand: 400,
        fuel: 10,
        step: Some(WarpStep::Check(3)),
        commission: Commission::default(),
        buffered: false,
        aids: Aids {
            cranes: 0b1111,
            chillers: 0b1111,
            surge: false,
        },
        voyage: Default::default(),
        activated_at_ms: None,
        blocked: None,
        grid_tier: 5,
        powered: true,
        medals_mask: 0b0010_0011,
    }
}

fn value(p: &SitePage, key: &str) -> Option<SiteValue> {
    p.rows.iter().find(|r| r.0 == key).map(|r| r.1.clone())
}

fn puts(r: &WarpGateReading) -> Vec<String> {
    let actions = page(r).actions;
    actions.iter().map(|a| a.key.to_string()).collect()
}

#[test]
fn the_ring_map_and_open_berths_show_what_is_going_on() {
    let p = page(&reading());
    assert_eq!(p.kind, "warp_gate");
    let text = |v: &str| Some(SiteValue::Text(v.into()));
    let named = |v: &str| Some(SiteValue::Item(v.into()));
    let state = Some(SiteValue::Key("warp_checking".into()));
    assert_eq!(value(&p, "endgame_state"), state);
    assert_eq!(value(&p, "warp_ring"), text("AMB m·· ··· ···"));
    assert_eq!(value(&p, "warp_sectors"), text("3 / 12"));
    assert_eq!(value(&p, "warp_east"), named("warp_sector_bearing_m"));
    assert_eq!(value(&p, "warp_testing"), text("25%"));
    assert_eq!(value(&p, "warp_demand"), text("400"));
    assert_eq!(value(&p, "warp_margin"), text("2"));
    assert_eq!(value(&p, "endgame_medals"), text("3 / 7"));
    // 东面工位占着、别的承力段还没上：能放的只有另外两个方位的承力段。
    let want = ["a", "m", "b"].map(|g| format!("put:warp_sector_bearing_{g}:1"));
    assert_eq!(puts(&reading()), want);
    let mut short = reading();
    (short.ring.berths, short.ring.passed, short.fuel) = ([None; 4], 0xFFF, 4);
    short.ring.grades = [Some(Grade::Mid); 12];
    assert_eq!(puts(&short), ["put:star_core_fuel:6"]);
    short.activated_at_ms = Some(1);
    assert!(puts(&short).is_empty());
    assert_eq!(SectorKind::at(3), SectorKind::Bearing);
}

#[test]
fn every_row_and_state_has_words_in_both_languages() {
    let mut hoist = reading();
    hoist.step = Some(WarpStep::Hoist(3));
    hoist.ring.berths[1] = Some(Berth {
        pos: 3,
        ..Berth::default()
    });
    let mut idle = reading();
    (idle.step, idle.blocked) = (None, Some(WarpGateBlocked::OpenRing(3)));
    let mut trial = reading();
    (trial.step, trial.ring.berths) = (Some(WarpStep::Trial), [None; 4]);
    let mut charge = trial;
    charge.step = Some(WarpStep::Charge(3));
    let mut lit = charge;
    (lit.step, lit.blocked) = (None, Some(WarpGateBlocked::AlreadyActivated));
    lit.activated_at_ms = Some(1);
    lit.voyage.running = true;
    let mut all = vec![reading(), hoist, idle, trial, charge, lit];
    for side in Side::ALL {
        let mut crane = hoist;
        crane.blocked = Some(WarpGateBlocked::NoCrane(side));
        all.push(crane);
    }
    for lang in [
        include_str!("../../../../assets/packs/default/lang/zh_cn.txt"),
        include_str!("../../../../assets/packs/default/lang/en_us.txt"),
    ] {
        for r in &all {
            for (key, v) in &page(r).rows {
                let line = match v {
                    SiteValue::Key(k) => format!("ui.site.value.{k} = "),
                    _ => format!("ui.site.row.{key} = "),
                };
                let found = lang.lines().find(|l| l.starts_with(&line));
                let found = found.unwrap_or_else(|| panic!("缺 {line}"));
                // 行标签里没有占位符，值就显示不出来。
                let slot = matches!(v, SiteValue::Key(_)) || found.contains("{v}");
                assert!(slot, "缺占位符 {found}");
            }
        }
    }
}
