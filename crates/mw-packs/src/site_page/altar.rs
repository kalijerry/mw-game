//! 仪式祭台站点页：储量、法阵、供奉台与仪式按钮。供奉物经背包放入。
//!
//! 催工仪式（`rite_tempo`）只加速工场内的常规加工设备（`industry.shop.set_haste`）：
//! 整厂生产线（`mw-mod-plant` / `mw-mod-powerplant`）与站点型机器（`SiteHost` 各站点）
//! 不受催工加速区域影响。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{AltarView, ALTAR_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<AltarView>>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn page(view: &AltarView) -> SitePage {
    let offered = view.offerings.get("base:herb_bundle").copied().unwrap_or(0);
    let charge = format!("{} / {}", view.cur, view.cap);
    let (status, value) = view.summon_status();
    let mut rows = vec![
        (status.into(), SiteValue::Text(value)),
        ("altar_charge".into(), SiteValue::Text(charge)),
        (
            "altar_circle".into(),
            SiteValue::Text(view.circle.to_string()),
        ),
        (
            "altar_regen".into(),
            SiteValue::Text(view.regen_per_s.to_string()),
        ),
        ("altar_herbs".into(), SiteValue::Text(offered.to_string())),
        (
            "altar_calm".into(),
            SiteValue::Text(view.calm_left_ms.div_ceil(1000).to_string()),
        ),
        (
            "altar_wet".into(),
            SiteValue::Text(view.wet_left_ms.div_ceil(1000).to_string()),
        ),
        (
            "altar_bounty".into(),
            SiteValue::Text(view.bounty_left_ms.div_ceil(1000).to_string()),
        ),
        (
            "altar_tempo".into(),
            SiteValue::Text(view.tempo_left_ms.div_ceil(1000).to_string()),
        ),
        (
            "altar_done".into(),
            SiteValue::Text(view.launched.to_string()),
        ),
    ];
    if let Some(cost) = view.summon_cost() {
        rows.insert(1, ("altar_cost".into(), SiteValue::Text(cost)));
    }
    if let Some(gaps) = view.ring_gaps() {
        rows.insert(1, ("altar_gaps".into(), SiteValue::Text(gaps)));
    }
    let act = |key: &'static str, target: &'static str, op: &'static str| SiteAction {
        key: key.into(),
        target: target.into(),
        op: op.into(),
        args: "".into(),
    };
    SitePage {
        kind: "altar".into(),
        rows,
        actions: vec![
            act("put:herb_bundle:1", "", ""),
            act("rite_grow", ALTAR_ID, "grow"),
            act("rite_calm", ALTAR_ID, "calm"),
            act("rite_irrigate", ALTAR_ID, "irrigate"),
            act("rite_refill", ALTAR_ID, "refill"),
            act("rite_harvest", ALTAR_ID, "harvest"),
            act("rite_tempo", ALTAR_ID, "tempo"),
            act("rite_echo", ALTAR_ID, "echo"),
            act("put:ritual_trigger:1", "", ""),
            act("put:ritual_planner:1", "", ""),
        ],
    }
}
