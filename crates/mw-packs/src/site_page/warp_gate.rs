//! 跃迁门的页面：走到哪一步、要多少电、断供还能撑多久，环图、各工位和勋章。

use super::endgame::{item, page as site, text};
use super::{SitePage, SiteValue};
use mw_mod_endgame_site::{
    contract, Commission, GateRing as Ring, Medal, Sector, Side, Voyage, WarpGateBlocked,
    WarpGateReading, WarpStep, CHARGE_STAGES, SECTOR_COUNT, VOYAGE_LEVELS, VOYAGE_MS,
    WARP_FUEL_REQUIRED,
};

/// 星核燃料的物品键。
const WARP_FUEL: &str = "star_core_fuel";

pub(super) fn page(r: &WarpGateReading) -> SitePage {
    let state = match (r.blocked, r.step) {
        (Some(WarpGateBlocked::AlreadyActivated), _) => "warp_activated",
        (Some(WarpGateBlocked::OpenRing(_)), _) => "warp_open_ring",
        (Some(WarpGateBlocked::Fuel { .. }), _) => "warp_missing_fuel",
        (Some(WarpGateBlocked::PowerTier { .. }), _) => "warp_power_tier",
        (Some(WarpGateBlocked::NoCrane(_)), _) => "warp_no_crane",
        (Some(WarpGateBlocked::NoChiller(_)), _) => "warp_no_chiller",
        (Some(WarpGateBlocked::Unpowered), _) => "warp_unpowered",
        (None, Some(WarpStep::Hoist(_))) => "warp_hoisting",
        (None, Some(WarpStep::Check(_))) => "warp_checking",
        (None, Some(WarpStep::Trial)) => "warp_trial",
        (None, _) => "warp_charging",
    };
    let c = &r.commission;
    let mut p = site("warp_gate", state);
    if let Some(WarpGateBlocked::NoCrane(side) | WarpGateBlocked::NoChiller(side)) = r.blocked {
        // 缺工装的方位按行标签显示，值是要摆的东西。
        let tool = match r.blocked {
            Some(WarpGateBlocked::NoCrane(_)) => "gate_crane",
            _ => "gate_chiller",
        };
        item(&mut p, side.key(), tool);
    }
    if r.demand > 0 {
        text(&mut p, "warp_demand", r.demand.to_string());
    }
    let lapse = r.ring.berths.iter().flatten().map(|b| b.lapse_ms);
    let lapse = lapse.chain([c.lapse_ms]).max().unwrap_or(0);
    if lapse > 0 {
        let left = Commission::lapse_limit(r.buffered).saturating_sub(lapse);
        text(&mut p, "warp_margin", left.div_ceil(1_000).to_string());
    }
    if let Some(step @ (WarpStep::Trial | WarpStep::Charge(_))) = r.step {
        let done = c.at_ms * 100 / step.duration_with(r.aids.surge);
        text(&mut p, "warp_step", format!("{done}%"));
    }
    let passed = r.ring.passed.count_ones();
    text(&mut p, "warp_sectors", format!("{passed} / {SECTOR_COUNT}"));
    text(&mut p, "warp_ring", ring_map(&r.ring));
    if r.aids.rail {
        let on = SiteValue::Key("warp_rail_on".into());
        p.rows.push(("warp_rail".into(), on));
    }
    berths(&mut p, &r.ring);
    super::warp_supply::rows(&mut p, r);
    let fuel = format!("{} / {WARP_FUEL_REQUIRED}", r.fuel);
    text(&mut p, "warp_fuel", fuel);
    let stage = format!("{} / {CHARGE_STAGES}", c.stage);
    text(&mut p, "warp_charge", stage);
    let medals = format!("{} / {}", r.medals_mask.count_ones(), Medal::ALL.len());
    text(&mut p, "endgame_medals", medals);
    if r.activated_at_ms.is_some() {
        voyage(&mut p, &r.voyage);
    }
    // 上得了环的件和没装够的燃料给放入按钮，点火后不再收。
    if r.activated_at_ms.is_none() {
        for sector in Sector::all() {
            if r.ring.target(sector, r.aids.cranes).is_ok() {
                p.add_put(sector.item_key(), 1);
            }
        }
        let short = WARP_FUEL_REQUIRED.saturating_sub(r.fuel).min(64);
        if short > 0 {
            p.add_put(WARP_FUEL, short as u32);
        }
    }
    for medal in Medal::ALL {
        let done = r.medals_mask & medal.bit() != 0;
        let row = if done { "medal_done" } else { "medal_missing" };
        // 勋章是记账标记，多数没有对应物品，名字从语言表取。
        let name = format!("warp_{}", medal.id().trim_start_matches("base:"));
        p.rows.push((row.into(), SiteValue::Key(name.into())));
    }
    p
}

/// 十二个环位三个一组，组就是方位；大写是试过的档位，小写是还在工位上，点是空位。
fn ring_map(ring: &Ring) -> String {
    let mut map = String::new();
    for pos in 0..SECTOR_COUNT {
        if pos > 0 && pos % 3 == 0 {
            map.push(' ');
        }
        map.push(match ring.grades[usize::from(pos)] {
            None => '·',
            Some(g) if ring.is_passed(pos) => g.letter(),
            Some(g) => g.letter().to_ascii_lowercase(),
        });
    }
    map
}

/// 每个开着的工位：哪个方位、在装哪种件、走到百分之几。
fn berths(p: &mut SitePage, ring: &Ring) {
    for (side, berth) in Side::ALL.into_iter().zip(&ring.berths) {
        let Some(b) = berth else { continue };
        let grade = ring.grades[usize::from(b.pos)];
        let sector = Sector::all().find(|s| {
            s.kind == mw_mod_endgame_site::SectorKind::at(b.pos)
                && Some(s.grade) == grade
                && s.prebuilt == b.prebuilt
        });
        if let Some(sector) = sector {
            item(p, side.key(), sector.item_key());
        }
        let row = if b.testing {
            "warp_testing"
        } else {
            "warp_hoisting_pct"
        };
        text(p, row, format!("{}%", b.at_ms * 100 / b.duration()));
    }
}

/// 点亮之后的远航：第几级合同、走到哪、这一级要带什么。
fn voyage(p: &mut SitePage, v: &Voyage) {
    text(
        p,
        "warp_voyage_level",
        format!("{} / {VOYAGE_LEVELS}", v.level + 1),
    );
    text(p, "warp_voyage_done", v.done.to_string());
    if v.running {
        text(
            p,
            "warp_voyage_step",
            format!("{}%", v.at_ms * 100 / VOYAGE_MS),
        );
    }
    for &(key, _) in contract(v.level) {
        item(p, "warp_voyage_goods", key);
    }
}

#[cfg(test)]
mod tests {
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
            prebuilt: false,
            tool: Some(Side::East),
            away: 0,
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
                rail: false,
            },
            voyage: Default::default(),
            activated_at_ms: None,
            blocked: None,
            grid_tier: 5,
            powered: true,
            medals_mask: 0b0010_0011,
            waiting: [1, 0, 0],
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
        let want = ["a", "m", "b", "pre"].map(|g| format!("put:warp_sector_bearing_{g}:1"));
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
        let mut railed = idle;
        railed.aids.rail = true;
        let mut all = vec![railed, reading(), hoist, idle, trial, charge, lit];
        for side in Side::ALL {
            let mut crane = hoist;
            crane.blocked = Some(WarpGateBlocked::NoCrane(side));
            all.push(crane);
        }
        for lang in [mw_core::i18n::BUILTIN_ZH_CN, mw_core::i18n::BUILTIN_EN_US] {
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
}
