//! 谐木苗床页。供料走背包事务，切换格子不消耗物品。
use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::garden::{Garden, GARDEN_ID, INPUTS};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};
pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<Garden>>()?;
    let g = views.get(&BlockPos::new(x, y, z))?;
    let mut rows = vec![(
        "garden_selected".into(),
        SiteValue::Text(g.selected().to_string()),
    )];
    for (i, (seed, seconds, sick, wall)) in g.beds().into_iter().enumerate() {
        let key = match (sick, wall) {
            (true, true) => "garden_isolated",
            (true, false) => "garden_sick",
            (false, true) => "garden_safe",
            (false, false) => "garden_open",
        };
        rows.push((
            key.into(),
            SiteValue::Text(format!("{} / {seconds}", i + 1)),
        ));
        if let Some(item) = seed {
            rows.push(("garden_seed".into(), SiteValue::Item(item.into())));
        }
    }
    let mut actions = vec![SiteAction {
        key: "garden_next".into(),
        target: GARDEN_ID.into(),
        op: "next".into(),
        args: "".into(),
    }];
    actions.extend(INPUTS.map(|key| SiteAction {
        key: format!("put:{key}:1").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }));
    Some(SitePage {
        kind: "garden".into(),
        rows,
        actions,
    })
}
