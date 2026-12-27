//! 跃迁门的页面：走到哪一步、这一步要多少电、断供还能撑多久，再逐项列出分段和勋章。

use super::endgame::{item, page as site, text};
use super::SitePage;
use mw_mod_endgame_site::{
    contract, Commission, Medal, Voyage, WarpGateBlocked, WarpGateReading, WarpSegment, WarpStep,
    CHARGE_STAGES, SECTORS, VOYAGE_LEVELS, VOYAGE_MS, WARP_FUEL_REQUIRED,
};

/// 星核燃料的物品键。
const WARP_FUEL: &str = "star_core_fuel";

pub(super) fn page(r: &WarpGateReading) -> SitePage {
    let state = match (r.blocked, r.step) {
        (Some(WarpGateBlocked::AlreadyActivated), _) => "warp_activated",
        (Some(WarpGateBlocked::MissingSegments(_)), _) => "warp_missing_segments",
        (Some(WarpGateBlocked::Fuel { .. }), _) => "warp_missing_fuel",
        (Some(WarpGateBlocked::PowerTier { .. }), _) => "warp_power_tier",
        (Some(WarpGateBlocked::NoCrane(_)), _) => "warp_no_crane",
        (Some(WarpGateBlocked::NoChiller(_)), _) => "warp_no_chiller",
        (Some(WarpGateBlocked::Unpowered), _) => "warp_unpowered",
        (None, Some(WarpStep::Hoist(_))) => "warp_hoisting",
        (None, Some(WarpStep::Check(_))) => "warp_checking",
        (None, Some(WarpStep::Trial)) => "warp_trial",
        (None, Some(WarpStep::Calibrate(_))) => "warp_calibrating",
        (None, _) => "warp_charging",
    };
    let c = &r.commission;
    let mut p = site("warp_gate", state);
    if let Some(WarpGateBlocked::NoCrane(side) | WarpGateBlocked::NoChiller(side)) = r.blocked {
        item(&mut p, "warp_side", side.item_key());
    }
    if let Some(step) = r.step {
        if let WarpStep::Hoist(seg) | WarpStep::Check(seg) = step {
            item(&mut p, "warp_testing", seg.item_key());
        }
        let done = c.at_ms * 100 / step.duration_with(r.light, r.aids.surge);
        text(&mut p, "warp_step", format!("{done}%"));
        let power = step.power_with(r.light, r.aids.surge);
        text(&mut p, "warp_demand", power.to_string());
        if c.lapse_ms > 0 {
            let left = Commission::lapse_limit(r.buffered).saturating_sub(c.lapse_ms);
            text(&mut p, "warp_margin", left.div_ceil(1_000).to_string());
        }
    }
    let count = |mask: u8| format!("{} / {}", mask.count_ones(), WarpSegment::ALL.len());
    text(&mut p, "warp_segments", count(r.segments_mask));
    text(&mut p, "warp_checked", count(c.checked));
    let fuel = format!("{} / {WARP_FUEL_REQUIRED}", r.fuel);
    text(&mut p, "warp_fuel", fuel);
    let sectors = format!("{} / {SECTORS}", c.sector);
    text(&mut p, "warp_sectors", sectors);
    let stage = format!("{} / {CHARGE_STAGES}", c.stage);
    text(&mut p, "warp_charge", stage);
    let medals = format!("{} / {}", r.medals_mask.count_ones(), Medal::ALL.len());
    text(&mut p, "endgame_medals", medals);
    if r.activated_at_ms.is_some() {
        voyage(&mut p, &r.voyage);
    }
    // 逐项列出，玩家看得出缺哪一段、哪一枚。
    for seg in WarpSegment::ALL {
        let row = match (r.segments_mask & seg.bit() != 0, c.checked & seg.bit() != 0) {
            (false, _) => "warp_seg_missing",
            (true, false) => "warp_seg_done",
            (true, true) => "warp_seg_checked",
        };
        item(&mut p, row, seg.item_key());
    }
    // 还缺的分段和燃料给放入按钮，点火后不再收。
    if r.activated_at_ms.is_none() {
        for seg in WarpSegment::ALL {
            if r.segments_mask & seg.bit() == 0 {
                p.add_put(seg.item_key(), 1);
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
        item(&mut p, row, medal.id().trim_start_matches("base:"));
    }
    p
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
    use super::super::SiteValue;
    use super::*;

    fn reading() -> WarpGateReading {
        WarpGateReading {
            segments_mask: 0b0111,
            fuel: 10,
            step: Some(WarpStep::Check(WarpSegment::Control)),
            commission: Commission {
                hoisted: 0b0111,
                checked: 0b0011,
                testing: Some(WarpSegment::Control),
                at_ms: 5_000,
                lapse_ms: 1_200,
                ..Commission::default()
            },
            buffered: false,
            light: false,
            aids: Default::default(),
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

    #[test]
    fn a_check_shows_its_segment_progress_power_and_margin() {
        let p = page(&reading());
        assert_eq!(p.kind, "warp_gate");
        let text = |v: &str| Some(SiteValue::Text(v.into()));
        let named = |v: &str| Some(SiteValue::Item(v.into()));
        let state = Some(SiteValue::Key("warp_checking".into()));
        assert_eq!(value(&p, "endgame_state"), state);
        assert_eq!(value(&p, "warp_testing"), named("warp_seg_control"));
        assert_eq!(value(&p, "warp_step"), text("25%"));
        assert_eq!(value(&p, "warp_demand"), text("600"));
        assert_eq!(value(&p, "warp_margin"), text("2"));
        assert_eq!(value(&p, "warp_segments"), text("3 / 4"));
        assert_eq!(value(&p, "warp_checked"), text("2 / 4"));
        assert_eq!(value(&p, "warp_charge"), text("0 / 5"));
        assert_eq!(value(&p, "endgame_medals"), text("3 / 7"));
        assert_eq!(value(&p, "warp_seg_checked"), named("warp_seg_structure"));
        assert_eq!(value(&p, "warp_seg_done"), named("warp_seg_control"));
        assert_eq!(value(&p, "warp_seg_missing"), named("warp_seg_assembly"));
        let puts = |r: &WarpGateReading| -> Vec<String> {
            let actions = page(r).actions;
            actions.iter().map(|a| a.key.to_string()).collect()
        };
        assert_eq!(puts(&reading()), ["put:warp_seg_assembly:1"]);
        let mut short = reading();
        (short.segments_mask, short.fuel) = (0b1111, 4);
        assert_eq!(puts(&short), ["put:star_core_fuel:6"]);
        short.activated_at_ms = Some(1);
        assert!(puts(&short).is_empty());
    }

    #[test]
    fn every_row_and_state_has_words_in_both_languages() {
        let mut trial = reading();
        trial.step = Some(WarpStep::Trial);
        let mut charge = trial;
        charge.step = Some(WarpStep::Charge(3));
        let mut hoist = trial;
        hoist.step = Some(WarpStep::Hoist(WarpSegment::Control));
        let mut crane = hoist;
        crane.blocked = Some(WarpGateBlocked::NoCrane(WarpSegment::Control));
        let mut chill = trial;
        chill.step = Some(WarpStep::Calibrate(3));
        let mut cold = chill;
        cold.blocked = Some(WarpGateBlocked::NoChiller(WarpSegment::Power));
        let mut lit = reading();
        lit.step = None;
        lit.blocked = Some(WarpGateBlocked::AlreadyActivated);
        lit.activated_at_ms = Some(1);
        lit.voyage.running = true;
        for lang in [
            include_str!("../../../../assets/packs/default/lang/zh_cn.txt"),
            include_str!("../../../../assets/packs/default/lang/en_us.txt"),
        ] {
            for r in [reading(), trial, charge, hoist, crane, chill, cold, lit] {
                for (key, v) in &page(&r).rows {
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
