//! 缆绳锚点的页面：建在哪种地方、缆放到第几段、通缆后能吊多少；停着时先说缺什么。

use super::super::{SitePage, SiteValue};
use mw_mod_tether::{Anchor, AnchorView, Stall};

/// 锚点的方块名。
const ANCHOR: &str = "base:tether_anchor_t6";

pub(in super::super) fn is_block(block: &str) -> bool {
    mw_world::glow::base_name(block) == ANCHOR
}

/// 锚点页面。
pub fn tether_page(view: &AnchorView) -> SitePage {
    let state = match view.stall {
        Some(Stall::NoSegment) => "tether_no_segment",
        Some(Stall::Power) => "plant_power",
        None if view.lowered == view.segments => "tether_anchored",
        None => "running",
    };
    let site = match view.anchor {
        Anchor::Sea => "tether_sea",
        Anchor::Plain => "tether_plain",
        Anchor::Mountain => "tether_mountain",
    };
    let key = |k: &'static str| SiteValue::Key(k.into());
    let text = |s: String| SiteValue::Text(s);
    let mut rows = vec![
        ("tether_state".into(), key(state)),
        ("tether_site".into(), key(site)),
        (
            "tether_lowered".into(),
            text(format!("{} / {}", view.lowered, view.segments)),
        ),
    ];
    if view.capacity_kg > 0 {
        let tonnes = view.capacity_kg / 1_000;
        rows.push(("tether_capacity".into(), text(format!("{tonnes} t"))));
    }
    SitePage {
        kind: "tether".into(),
        rows,
        actions: Vec::new(),
    }
}
