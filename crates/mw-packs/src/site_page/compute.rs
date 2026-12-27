//! 汇聚交换机柜的页面：这间机房几台机柜在跑、给库网多少算力。

use super::{SitePage, SiteValue};
use mw_mod_datacenter::Tally;

/// 交换机柜页面。
pub fn compute_page(t: &Tally) -> SitePage {
    let row = |key: &'static str, value: String| (key.into(), SiteValue::Text(value));
    SitePage {
        kind: "compute".into(),
        rows: vec![
            row("compute_racks", format!("{} / {}", t.running, t.racks)),
            row("compute_optical", format!("{} / {}", t.linked, t.optical)),
            row("compute_sched", t.sched.to_string()),
            row("compute_accel", t.accel.to_string()),
            row("compute_air", t.air.to_string()),
            row("compute_throttled", t.throttled.to_string()),
            row("compute_units", t.units.to_string()),
            row("compute_slots", t.slots.to_string()),
        ],
        actions: Vec::new(),
    }
}
