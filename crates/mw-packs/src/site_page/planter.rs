//! 区域种植装置页：种子、供电和种下的格数。种子靠手持右键或贴着的箱子放入。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{PlanterView, PLANTER_BLOCK};
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};

pub(super) fn is_block(block: &str) -> bool {
    block == PLANTER_BLOCK
}

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<PlanterView>>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn page(view: &PlanterView) -> SitePage {
    let seed = view.seeds.map_or_else(
        || SiteValue::Key("planter_none".into()),
        |(s, _)| SiteValue::Item(s.into()),
    );
    let count = view.seeds.map_or(0, |(_, n)| n);
    let power = if view.powered() {
        "planter_on"
    } else {
        "planter_off"
    };
    let rows = vec![
        ("planter_seed".into(), seed),
        ("planter_count".into(), SiteValue::Text(count.to_string())),
        ("planter_power".into(), SiteValue::Key(power.into())),
        (
            "planter_sown".into(),
            SiteValue::Text(view.sown.len().to_string()),
        ),
    ];
    // 装着一种时只列它；空着时全部列出。
    let actions = mw_mod_magic::PLANTER_SEEDS
        .iter()
        .filter(|&&s| view.seeds.is_none_or(|(held, _)| held == s))
        .map(|item| SiteAction {
            key: format!("put:{item}:1").into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        })
        .collect();
    SitePage {
        kind: "planter".into(),
        rows,
        actions,
    }
}
