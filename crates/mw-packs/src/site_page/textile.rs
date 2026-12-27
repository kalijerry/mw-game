//! 缝纫台与富集台站点页：台上有什么，以及放料、缝制、退料的按钮。成品从出货盘取。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{dye_item, DyeView, EnrichView, SewingView, DYE_COLORS, DYE_ID};
use mw_mod_magic::{ENRICH_ID, ENRICH_ORES, SEWING_ID, SEWING_MATERIALS};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};
use std::borrow::Cow;

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    if let Some((_, views)) = sim.snapshot::<SiteViews<SewingView>>() {
        if let Some(view) = views.get(&pos) {
            return Some(sewing(view));
        }
    }
    if let Some((_, views)) = sim.snapshot::<SiteViews<EnrichView>>() {
        if let Some(view) = views.get(&pos) {
            return Some(enriching(view));
        }
    }
    let (_, views) = sim.snapshot::<SiteViews<DyeView>>()?;
    views.get(&pos).map(|v| dyeing(v))
}

fn action(key: impl Into<Cow<'static, str>>, target: &str, op: &str, args: &str) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: target.to_owned().into(),
        op: op.to_owned().into(),
        args: args.to_owned().into(),
    }
}

fn sewing(view: &SewingView) -> SitePage {
    let mut actions = vec![
        action("put:cloth:4", "", "", ""),
        action("put:cloth:8", "", "", ""),
    ];
    for plate in &SEWING_MATERIALS[1..] {
        actions.push(action(format!("put:{plate}:2"), "", "", ""));
        actions.push(action(format!("put:{plate}:4"), "", "", ""));
    }
    let garments = [
        ("jacket", "sew_jacket"),
        ("hood", "sew_hood"),
        ("gloves", "sew_gloves"),
    ];
    for (what, key) in garments {
        actions.push(action(key, SEWING_ID, "sew", &format!("{what} 1")));
        for tier in [2, 3] {
            let args = format!("{what} {tier}");
            actions.push(action(format!("{key}_t{tier}"), SEWING_ID, "sew", &args));
        }
    }
    if view.stored.iter().any(|&n| n > 0) {
        actions.push(action("cloth_back", SEWING_ID, "withdraw", ""));
    }
    let rows = ["cloth", "bronze", "steel"]
        .into_iter()
        .zip(view.stored)
        .map(|(k, n)| (k.into(), SiteValue::Text(n.to_string())))
        .collect();
    SitePage {
        kind: "sewing".into(),
        rows,
        actions,
    }
}

fn enriching(view: &EnrichView) -> SitePage {
    let mut rows: Vec<(Cow<'static, str>, SiteValue)> =
        vec![("rigid".into(), SiteValue::Text(view.rigid.to_string()))];
    let mut actions = Vec::new();
    for (i, (ore, _)) in ENRICH_ORES.iter().enumerate() {
        let queued = view.queue.filter(|q| usize::from(q.0) == i);
        if view.queue.is_some() && queued.is_none() {
            continue;
        }
        if let Some((_, n)) = queued {
            rows.push(("ore".into(), SiteValue::Item((*ore).to_owned())));
            rows.push(("ore_count".into(), SiteValue::Text(n.to_string())));
            actions.push(action("ore_back", ENRICH_ID, "withdraw", ""));
        }
        actions.push(action(format!("put:{ore}:1"), "", "", ""));
        actions.push(action(format!("put:{ore}:8"), "", "", ""));
    }
    SitePage {
        kind: "enrich".into(),
        rows,
        actions,
    }
}

fn dyeing(view: &DyeView) -> SitePage {
    let mut rows: Vec<(Cow<'static, str>, SiteValue)> =
        vec![("water".into(), SiteValue::Text(view.water.to_string()))];
    let mut actions = vec![action("put:bucket_water:1", "", "", "")];
    for (prefix, pile, row) in [
        ("dye_", view.dye, "dye"),
        ("carpet_", view.carpet, "carpet"),
    ] {
        for i in 0..DYE_COLORS.len() {
            if pile.is_some_and(|p| usize::from(p.0) != i) {
                continue;
            }
            let item = dye_item(prefix, i as u8);
            if let Some((_, n)) = pile {
                rows.push((row.into(), SiteValue::Item(item.clone())));
                rows.push(("pile_count".into(), SiteValue::Text(n.to_string())));
            }
            actions.push(action(format!("put:{item}:1"), "", "", ""));
        }
    }
    if view.dye.is_some() || view.carpet.is_some() {
        actions.push(action("vat_back", DYE_ID, "withdraw", ""));
    }
    SitePage {
        kind: "dye".into(),
        rows,
        actions,
    }
}
