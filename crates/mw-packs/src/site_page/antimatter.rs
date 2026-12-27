//! 磁阱和转运台的页面：存了几份、后备电还能撑多久，瓶到哪了。

use super::{SitePage, SiteValue};
use mw_mod_antimatter::{DockView, TrapView};

/// 磁阱页面。
pub fn antimatter_page(view: &TrapView) -> SitePage {
    let row = |key: &'static str, value: String| (key.into(), SiteValue::Text(value));
    SitePage {
        kind: "antimatter".into(),
        rows: vec![
            row(
                "antimatter_stock",
                format!("{} / {}", view.stored, view.capacity),
            ),
            row(
                "antimatter_reserve",
                (view.reserve_millis / 1000).to_string(),
            ),
        ],
        actions: Vec::new(),
    }
}

/// 转运台页面。
pub fn antimatter_dock_page(view: &DockView) -> SitePage {
    let row = |key: &'static str, value: u64| (key.into(), SiteValue::Text(value.to_string()));
    SitePage {
        kind: "antimatter_dock".into(),
        rows: vec![
            row("antimatter_bottle", view.units),
            row("antimatter_travel", view.travel_millis / 1000),
            row("antimatter_left", view.left_millis / 1000),
        ],
        actions: Vec::new(),
    }
}
