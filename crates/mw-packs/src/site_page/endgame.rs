//! 终局设备的页面：状态放第一行，缺什么直接写出来。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_endgame_site::{
    Blocked, CatalystReading, CatalystWait, EndgameView, Medal, Node, ResolverReading,
    TowerReading, TowerStatus, WarpGateBlocked, WarpGateReading, WarpSegment, BATCH_STEPS,
    FED_STEPS, FULL_STEPS, GRAVITY_PRESS, WARP_FUEL_REQUIRED, WARP_GATE_CORE,
};

const TOWER_CORE: &str = "base:vault_core";
const CATALYST_CONTROLLER: &str = "base:catalyst_forge_controller";
const GYRO_CONTROLLER: &str = "base:gyro_forge_controller";
const RESOLVER_CONTROLLER: &str = "base:resolver_controller_t";

pub(super) fn is_block(block: &str) -> bool {
    [
        TOWER_CORE,
        CATALYST_CONTROLLER,
        GYRO_CONTROLLER,
        WARP_GATE_CORE,
        GRAVITY_PRESS,
    ]
    .contains(&block)
        || block.starts_with(RESOLVER_CONTROLLER)
}

pub(super) fn page(kind: &'static str, state: &'static str) -> SitePage {
    SitePage {
        kind: kind.into(),
        rows: vec![("endgame_state".into(), SiteValue::Key(state.into()))],
        actions: Vec::new(),
    }
}

pub(super) fn text(page: &mut SitePage, key: &'static str, value: String) {
    page.rows.push((key.into(), SiteValue::Text(value)));
}

fn item(page: &mut SitePage, key: &'static str, value: &str) {
    page.rows.push((key.into(), SiteValue::Item(value.into())));
}

fn tower(t: &TowerReading) -> SitePage {
    let state = match t.status {
        TowerStatus::Active => "running",
        TowerStatus::MissingStabilizers(_) => "tower_stabilizers",
        TowerStatus::Overfull(_) => "tower_overfull",
    };
    let mut p = page("vault_tower", state);
    match &t.status {
        TowerStatus::Active => {}
        TowerStatus::MissingStabilizers(at) => {
            for [x, y, z] in at {
                text(&mut p, "endgame_gap", format!("{x} {y} {z}"));
            }
        }
        TowerStatus::Overfull(n) => text(&mut p, "endgame_excess", n.to_string()),
    }
    text(&mut p, "endgame_layers", t.layers.to_string());
    text(
        &mut p,
        "endgame_stored",
        format!("{} / {}", t.stored, t.capacity),
    );
    p
}

fn resolver(r: &ResolverReading) -> SitePage {
    // 产物没出清比下一批的缺料更该先处理。
    let (state, missing) = match r.blocked {
        _ if r.owed > 0 => ("resolver_output_full", Some(r.owed)),
        _ if r.running => ("running", None),
        Some(Blocked::LevelTooLow { need, .. }) => ("resolver_level", Some(u64::from(need))),
        Some(Blocked::Samples { missing }) => ("resolver_samples", Some(u64::from(missing))),
        Some(Blocked::WorkingFluid { missing_ml }) => ("resolver_fluid", Some(missing_ml / 1000)),
        Some(Blocked::OutputSpace { .. }) => ("resolver_hot_full", None),
        Some(Blocked::Busy) | None => ("idle", None),
    };
    let mut p = page("resolver", state);
    if let Some(n) = missing {
        text(&mut p, "endgame_short", n.to_string());
    }
    text(&mut p, "endgame_level", r.level.to_string());
    let rings = r.rings;
    text(
        &mut p,
        "endgame_rings",
        format!("{} / {} / {}", rings.compress, rings.lag, rings.stable),
    );
    text(&mut p, "endgame_batches", r.batches.to_string());
    p
}

fn catalyst(r: &CatalystReading) -> SitePage {
    let state = match r.wait {
        _ if r.running => "running",
        Some(CatalystWait::Items) => "catalyst_items",
        Some(CatalystWait::Catalyst) => "catalyst_fluid",
        Some(CatalystWait::ResidueFull) => "catalyst_residue_full",
        Some(CatalystWait::OutputFull) => "catalyst_output_full",
        None => "idle",
    };
    let mut p = page("catalyst_forge", state);
    if let Some(percent) = r.focus {
        text(&mut p, "catalyst_focus", format!("{percent}%"));
    }
    text(&mut p, "endgame_batches", r.batches.to_string());
    milestones(&mut p, r);
    p
}

/// 里程碑三条轨道的进度、剩余点数和每个节点的开关按钮。
fn milestones(p: &mut SitePage, r: &CatalystReading) {
    let next = |v: u64, steps: [u64; 3], unit: u64| match steps.iter().find(|&&s| v < s) {
        Some(s) => format!("{} / {}", v / unit, s / unit),
        None => format!("{}", v / unit),
    };
    let batches = next(u64::from(r.batches), BATCH_STEPS, 1);
    text(p, "catalyst_made", batches);
    text(p, "catalyst_fed", next(r.fed_ml, FED_STEPS, 1000));
    text(
        p,
        "catalyst_full",
        next(r.nodes.full_ms, FULL_STEPS, 60_000),
    );
    let free = r.points().saturating_sub(r.nodes.spent());
    text(p, "catalyst_points", format!("{free} / {}", r.points()));
    for node in Node::ALL {
        if !r.can_toggle(node) {
            continue;
        }
        let verb = if r.nodes.has(node) { "drop" } else { "pick" };
        p.actions.push(SiteAction {
            key: format!("catalyst_node_{verb}:{}", node.key()).into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
    }
}

fn warp_gate(r: &WarpGateReading) -> SitePage {
    let state = match r.blocked {
        Some(WarpGateBlocked::AlreadyActivated) => "warp_activated",
        Some(WarpGateBlocked::MissingSegments(_)) => "warp_missing_segments",
        Some(WarpGateBlocked::Fuel { .. }) => "warp_missing_fuel",
        Some(WarpGateBlocked::PowerTier { .. }) => "warp_power_tier",
        Some(WarpGateBlocked::Unpowered) => "warp_unpowered",
        None => "running",
    };
    let mut p = page("warp_gate", state);
    text(
        &mut p,
        "warp_segments",
        format!("{} / 4", (r.segments_mask & 0b1111).count_ones()),
    );
    text(
        &mut p,
        "warp_fuel",
        format!("{} / {}", r.fuel, WARP_FUEL_REQUIRED),
    );
    let pct = if r.charge_target_ms == 0 {
        0
    } else {
        (r.charge_ms.saturating_mul(100) / r.charge_target_ms).min(100)
    };
    text(&mut p, "warp_charge", format!("{pct}%"));
    text(
        &mut p,
        "endgame_medals",
        format!("{} / {}", r.medals_mask.count_ones(), Medal::ALL.len()),
    );
    // 逐项列出，玩家看得出缺哪一段、哪一枚。
    for seg in WarpSegment::ALL {
        let done = r.segments_mask & seg.bit() != 0;
        let row = if done {
            "warp_seg_done"
        } else {
            "warp_seg_missing"
        };
        item(&mut p, row, seg.item_key());
    }
    for medal in Medal::ALL {
        let done = r.medals_mask & medal.bit() != 0;
        let row = if done { "medal_done" } else { "medal_missing" };
        item(&mut p, row, medal.id().trim_start_matches("base:"));
    }
    p
}

/// 终局设备页面。
pub fn endgame_page(view: &EndgameView) -> SitePage {
    match view {
        EndgameView::Tower(t) => tower(t),
        EndgameView::Resolver(r) => resolver(r),
        EndgameView::Catalyst(r) => catalyst(r),
        EndgameView::WarpGate(r) => warp_gate(r),
        EndgameView::Gravity(r) => super::gravity::page(r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tower_missing_a_stabilizer_says_where() {
        let p = tower(&TowerReading {
            layers: 2,
            capacity: 200,
            stored: 50,
            status: TowerStatus::MissingStabilizers(vec![[1, 2, 3]]),
        });
        assert_eq!(p.rows[0].1, SiteValue::Key("tower_stabilizers".into()));
        assert_eq!(p.rows[1].1, SiteValue::Text("1 2 3".into()));
        assert_eq!(p.rows[3].1, SiteValue::Text("50 / 200".into()));
    }

    #[test]
    fn the_blocks_with_a_page_are_the_two_controllers() {
        assert!(is_block("base:vault_core"));
        assert!(is_block("base:resolver_controller_t5"));
        assert!(is_block(WARP_GATE_CORE));
        assert!(!is_block("base:resolver_shell_t5"));
    }

    #[test]
    fn warp_gate_page_reports_segments_fuel_charge_and_medals() {
        let p = warp_gate(&WarpGateReading {
            segments_mask: 0b0111,
            fuel: 10,
            charge_ms: 5_000,
            charge_target_ms: 10_000,
            activated_at_ms: None,
            blocked: Some(WarpGateBlocked::MissingSegments(0b1000)),
            grid_tier: 5,
            powered: false,
            medals_mask: 0b0010_0011,
        });
        assert_eq!(p.kind, "warp_gate");
        assert_eq!(p.rows[0].1, SiteValue::Key("warp_missing_segments".into()));
        assert_eq!(p.rows[1].1, SiteValue::Text("3 / 4".into()));
        assert_eq!(p.rows[2].1, SiteValue::Text("10 / 10".into()));
        assert_eq!(p.rows[3].1, SiteValue::Text("50%".into()));
        assert_eq!(p.rows[4].1, SiteValue::Text("3 / 7".into()));
        let row = |i: usize| (p.rows[i].0.as_ref(), p.rows[i].1.clone());
        let named = |k: &str| SiteValue::Item(k.into());
        assert_eq!(row(5), ("warp_seg_done", named("warp_seg_structure")));
        assert_eq!(row(8), ("warp_seg_missing", named("warp_seg_assembly")));
        assert_eq!(row(9), ("medal_done", named("primal_medal")));
        assert_eq!(row(11), ("medal_missing", named("medal_star_forge")));
        assert_eq!(p.rows.len(), 5 + 4 + 7);
        // 每种行在两份语言表里都有行模板，否则窗口只显示语言键。
        for lang in [
            include_str!("../../../../assets/packs/default/lang/zh_cn.txt"),
            include_str!("../../../../assets/packs/default/lang/en_us.txt"),
        ] {
            for (key, _) in &p.rows {
                let line = format!("ui.site.row.{key} = ");
                assert!(lang.lines().any(|l| l.starts_with(&line)), "缺 {line}");
            }
        }
    }
}
