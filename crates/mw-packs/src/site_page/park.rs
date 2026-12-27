//! 管廊进出口站和气柜的页面：这一秒经手什么、为什么拿不满，和全园的用能账。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_utility::{ParkView, Part as ParkPart, Short as ParkShort};

const STATIONS: [&str; 3] = ["base:park_inlet", "base:park_outlet", "base:gas_holder"];

pub(super) fn is_block(block: &str) -> bool {
    STATIONS.contains(&mw_world::glow::base_name(block))
}

fn short(s: ParkShort) -> &'static str {
    match s {
        ParkShort::NoPipe => "park_no_pipe",
        ParkShort::NoSource => "park_no_source",
        ParkShort::Mixed => "park_mixed",
        ParkShort::Supply => "park_supply",
        ParkShort::Bore => "park_bore",
    }
}

/// 管廊站页面。
pub fn park_page(view: &ParkView) -> SitePage {
    let mut page = SitePage {
        kind: match view.part {
            ParkPart::Inlet => "park_inlet",
            ParkPart::Holder => "park_holder",
            _ => "park_outlet",
        }
        .into(),
        rows: Vec::new(),
        actions: Vec::new(),
    };
    let mut row = |key: String, value: SiteValue| page.rows.push((key.into(), value));
    if let Some(fluid) = &view.fluid {
        row("park_fluid".into(), SiteValue::Fluid(fluid.clone()));
    }
    row("park_moved".into(), SiteValue::Text(view.moved.to_string()));
    if let Some(s) = view.short {
        row("park_short".into(), SiteValue::Key(short(s).into()));
    }
    if let Some((stored, capacity)) = view.level {
        let level = format!("{stored} / {capacity}");
        row("park_level".into(), SiteValue::Text(level));
    }
    row("park_coal".into(), SiteValue::Text(view.coal.to_string()));
    for (fluid, a) in &view.ledger {
        let text = format!("{} / {} / {}", a.delivered, a.lost, a.vented);
        row(format!("park_ledger.{fluid}"), SiteValue::Text(text));
    }
    if view.part == ParkPart::Outlet {
        let level = format!("park_priority_{}", view.priority);
        row("park_priority".into(), SiteValue::Key(level.into()));
        page.actions.push(SiteAction {
            key: "park_priority".into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
    }
    page
}
