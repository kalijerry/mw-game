//! 磁阱的页面：存了几份、后备电还能撑多久。

use super::{SitePage, SiteValue};
use mw_mod_antimatter::TrapView;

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
