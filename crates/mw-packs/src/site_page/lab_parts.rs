//! 基因实验室页面里外接部件的那一段：接了哪几台、能按什么。

use super::{SiteAction, SitePage, SiteValue};
use crate::{CultureView, LabPart, LAB_ID};

pub(super) fn describe(view: &CultureView, page: &mut SitePage) {
    let has = |part| view.parts.contains(&part);
    // 缺的部件排在最前，几台拼一行：一行最多九个字，再长窗口里会被截断。
    let mut missing: Vec<&str> = [
        (LabPart::Sampler, "取样台"),
        (LabPart::Injector, "注入台"),
        (LabPart::Acclimator, "驯化舱"),
        (LabPart::Incubator, "培养箱"),
        (LabPart::Chamber, "定向诱变舱"),
        (LabPart::Writer, "模板刻录台"),
        (LabPart::Vat, "培育槽"),
    ]
    .into_iter()
    .filter(|&(part, _)| !has(part))
    .map(|(_, name)| name)
    .collect();
    if !view.has_vat() {
        missing.insert(0, "培养罐或发酵缸");
    }
    let mut lines: Vec<String> = Vec::new();
    for name in missing {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + name.chars().count() <= 9 => {
                *line = format!("{line}、{name}");
            }
            _ => lines.push(name.into()),
        }
    }
    let rows = lines
        .into_iter()
        .map(|line| ("lab_missing".into(), SiteValue::Text(line)));
    page.rows.splice(0..0, rows);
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
