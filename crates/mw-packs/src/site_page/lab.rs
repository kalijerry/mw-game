//! 基因实验室页面：培养罐与实验台状态、耗材放入、个体放取、取样与基因杂交预览。

use super::{SiteAction, SitePage, SiteValue};
use crate::LabPart;
use mw_runtime::{Coord, World};

const LOCI: [&str; 6] = [
    "species",
    "work",
    "life",
    "fecundity",
    "temp_tol",
    "humid_tol",
];

fn cross_preview(view: &mw_mod_culture::CultureView) -> Option<SiteValue> {
    let g0 = view.genomes.first()?;
    let g1 = view.genomes.get(1)?;
    let total = g0.genes.len().min(g1.genes.len()).min(LOCI.len());
    let ready = (0..total)
        .filter(|&i| g0.is_identified(i) && g1.is_identified(i))
        .count();
    let Some((target_locus, _)) = &view.target else {
        return Some(SiteValue::Text(format!("{ready}/{total}")));
    };
    let Some(idx) = LOCI.iter().position(|l| l == target_locus) else {
        return Some(SiteValue::Text(format!("{ready}/{total}")));
    };
    if idx >= total || !g0.is_identified(idx) || !g1.is_identified(idx) {
        return Some(SiteValue::Text(format!(
            "{target_locus}:locked ({ready}/{total})"
        )));
    }
    let a = g0.genes[idx];
    let b = g1.genes[idx];
    let pairs = [
        (a.first, b.first),
        (a.first, b.second),
        (a.second, b.first),
        (a.second, b.second),
    ];
    // 统计四配子中任一同型纯合（x == y）的占比，不依赖基因表即可展示。
    let hom = pairs.iter().filter(|(x, y)| x == y).count();
    Some(SiteValue::Text(format!(
        "{ready}/{total} {target_locus}:hom {hom}/4"
    )))
}

fn milestones_value(view: &mw_mod_culture::CultureView) -> SiteValue {
    let m = view.milestones;
    let mut done = Vec::new();
    for (flag, name) in [
        (m.cultured, "cultured"),
        (m.sampled, "sampled"),
        (m.injected, "injected"),
        (m.acclimated, "acclimated"),
        (m.domesticated, "domesticated"),
        (m.archived, "archived"),
    ] {
        if flag {
            done.push(name);
        }
    }
    if done.is_empty() {
        SiteValue::Key("empty".into())
    } else {
        SiteValue::Text(done.join(","))
    }
}

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    use mw_mod_culture::{CultureSnapshot, CULTURE_ID};
    let (_, views) = sim.snapshot::<CultureSnapshot>()?;
    let view = views.get(&mw_runtime::BlockPos::new(x, y, z))?;
    let act = |key: &'static str, op: &'static str, args: &'static str| SiteAction {
        key: key.into(),
        target: CULTURE_ID.into(),
        op: op.into(),
        args: args.into(),
    };
    let stock: Vec<String> = view
        .stock
        .iter()
        .map(|(id, n)| format!("{id} ×{n}"))
        .collect();
    let lab_state = match (&view.lab_stall, view.busy) {
        (Some(_), _) => "stalled",
        (None, true) => "busy",
        (None, false) => "idle",
    };
    let vat_state = if view.vat_stall.is_some() || !view.has_vat() {
        "stalled"
    } else {
        "running"
    };
    let (known, total) = view.bank;
    let put = |item: String, n: u32| SiteAction {
        key: format!("put:{item}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    };
    let mut supplies = Vec::new();
    if view.needs_strain() && view.has_vat() {
        supplies.extend(
            [
                "yeast",
                "enzyme",
                "culture",
                "cellulose",
                "lactic",
                "acetic",
            ]
            .map(|s| put(format!("strain_{s}"), 1)),
        );
    } else if !view.needs_strain() {
        supplies.push(act("strain_out", "remove", ""));
    }
    supplies
        .extend(mw_mod_culture::SUPPLY_ITEMS.map(|i| put(i.into(), mw_mod_culture::SUPPLY_BATCH)));
    let mut page = SitePage {
        kind: "lab".into(),
        rows: vec![
            ("bank".into(), SiteValue::Text(format!("{known} / {total}"))),
            (
                "bank_loci".into(),
                SiteValue::Text(format!(
                    "{} / {}",
                    view.bank_loci_covered, view.bank_loci_total
                )),
            ),
            ("lab_milestones".into(), milestones_value(view)),
            ("lab".into(), SiteValue::Key(lab_state.into())),
            ("vat".into(), SiteValue::Key(vat_state.into())),
            ("colony".into(), SiteValue::Text(view.colony.to_string())),
            (
                "genomes".into(),
                SiteValue::Text(view.genomes.len().to_string()),
            ),
            (
                "stock".into(),
                if stock.is_empty() {
                    SiteValue::Key("empty".into())
                } else {
                    SiteValue::Text(stock.join("，"))
                },
            ),
        ],
        actions: vec![
            act("power_on", "power", "32 200"),
            act("power_off", "power", "0 0"),
            act("nutrient_on", "nutrient", "true"),
            act("nutrient_off", "nutrient", "false"),
        ],
    };
    page.actions.extend(supplies);
    super::lab_parts::describe(view, &mut page);
    let specimen = view.specimen();
    let sex = match &specimen {
        Some((true, _)) => "queen",
        Some((false, _)) => "drone",
        None => "empty",
    };
    page.rows
        .push(("specimen".into(), SiteValue::Key(sex.into())));
    // 放取个体要动背包，由客户端处理，不走站点命令。
    for key in ["specimen_queen", "specimen_drone", "specimen_take"] {
        page.actions.push(SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
    }
    if let Some((_, allele)) = &view.target {
        page.rows
            .push(("target".into(), SiteValue::Key(allele.clone().into())));
        page.actions.push(act("next_target", "next_target", ""));
    }
    if let Some(preview) = cross_preview(view) {
        page.rows.push(("cross_preview".into(), preview));
    }
    if let Some((_, hex)) = specimen {
        let has = |part| view.parts.contains(&part);
        if view.target.is_some() && has(LabPart::Injector) {
            page.actions.push(act("inject", "inject_first", ""));
        }
        if has(LabPart::Acclimator) {
            page.actions
                .push(act("acclimate_temp", "acclimate_first", "temp_tol"));
            page.actions
                .push(act("acclimate_humid", "acclimate_first", "humid_tol"));
        }
        for locus in LOCI.into_iter().filter(|_| has(LabPart::Sampler)) {
            page.actions.push(SiteAction {
                key: format!("sample_{locus}").into(),
                target: CULTURE_ID.into(),
                op: "sample".into(),
                args: format!("{hex} {locus}").into(),
            });
        }
    }
    Some(page)
}
