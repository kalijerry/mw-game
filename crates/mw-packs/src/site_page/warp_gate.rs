//! 跃迁门的页面：走到哪一步、要多少电、断供还能撑多久，环图、各工位和勋章。

use super::endgame::{item, page as site, text};
use super::SitePage;
use mw_mod_endgame_site::{
    contract, Commission, GateRing as Ring, Medal, Sector, Side, Voyage, WarpGateBlocked,
    WarpGateReading, WarpStep, CHARGE_STAGES, CHECK_MS, HOIST_MS, SECTOR_COUNT, VOYAGE_LEVELS,
    VOYAGE_MS, WARP_FUEL_REQUIRED,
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
    berths(&mut p, &r.ring);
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
        item(&mut p, row, medal.id().trim_start_matches("base:"));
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
            s.kind == mw_mod_endgame_site::SectorKind::at(b.pos) && Some(s.grade) == grade
        });
        if let Some(sector) = sector {
            item(p, side.key(), sector.item_key());
        }
        let (row, total) = if b.testing {
            ("warp_testing", CHECK_MS)
        } else {
            ("warp_hoisting_pct", HOIST_MS)
        };
        text(p, row, format!("{}%", b.at_ms * 100 / total));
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
#[path = "warp_gate_tests.rs"]
mod tests;
