//! 基因实验室页面里外接部件的那一段：接了哪几台、能按什么。

use super::{SiteAction, SitePage, SiteValue};
use crate::{CultureView, LabPart, LAB_ID};

pub(super) fn describe(view: &CultureView, page: &mut SitePage) {
    let has = |part| view.parts.contains(&part);
    for (row, part) in [
        ("part_chamber", LabPart::Chamber),
        ("part_writer", LabPart::Writer),
        ("part_vat", LabPart::Vat),
        ("part_sampler", LabPart::Sampler),
        ("part_injector", LabPart::Injector),
        ("part_acclimator", LabPart::Acclimator),
        ("part_incubator", LabPart::Incubator),
        ("part_ferment", LabPart::Ferment),
        ("part_culture", LabPart::Culture),
    ] {
        let state = if has(part) { "attached" } else { "missing" };
        page.rows.push((row.into(), SiteValue::Key(state.into())));
    }
    let mut act = |key: &'static str, op: &'static str, args: &'static str| {
        page.actions.push(SiteAction {
            key: key.into(),
            target: LAB_ID.into(),
            op: op.into(),
            args: args.into(),
        });
    };
    if has(LabPart::Incubator) {
        for (key, strain) in [
            ("incubate_yeast", "yeast"),
            ("incubate_enzyme", "enzyme"),
            ("incubate_culture", "culture"),
            ("incubate_leach", "leach"),
        ] {
            act(key, "incubate", strain);
        }
    }
    if has(LabPart::Chamber) && view.has_pair() {
        act("mutate", "mutate_first", "");
    }
    if has(LabPart::Writer) {
        if view.target.is_some() {
            act("template_pick", "template_pick", "");
        }
        act("template_write", "template_write", "");
    }
    if has(LabPart::Vat) && view.template {
        act("grow_queen", "grow_template", "true");
        act("grow_drone", "grow_template", "false");
    }
    if has(LabPart::Writer) || view.template {
        for (locus, pick) in &view.draft {
            let value = pick.clone().unwrap_or_else(|| "unpicked".into());
            page.rows
                .push((format!("tpl_{locus}").into(), SiteValue::Key(value.into())));
        }
        let state = if view.template { "written" } else { "blank" };
        page.rows
            .push(("template".into(), SiteValue::Key(state.into())));
    }
}
