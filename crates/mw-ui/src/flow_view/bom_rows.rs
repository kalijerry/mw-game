//! 扁平 BOM 清单行模型构造。

use mw_items::bom::BomSummary;

use super::bom_tip::key_display_name;
use crate::draw::Color;
use crate::i18n::{tr, tr_args};
use crate::theme::{ACCENT, ENERGY, GOOD, TEXT_DIM, WARN};

pub(super) enum FlatRow {
    Section(String),
    Item(String, String, String, Color),
    Banner(String, Color),
}

pub(super) fn build_rows(s: &BomSummary, missing_only: bool) -> Vec<FlatRow> {
    let mut rows = Vec::new();
    if s.cycle_broken {
        let keys = s.cycle_keys.join(" -> ");
        rows.push(FlatRow::Banner(
            tr_args("ui.bom.tip.cycle", &[("keys", &keys)]),
            WARN,
        ));
    }
    if s.has_unresolved {
        rows.push(FlatRow::Banner(tr("ui.bom.tip.unresolved"), ACCENT));
    }
    rows.push(FlatRow::Section(tr("ui.bom.section.raw")));
    let mut raw_n = 0usize;
    for r in &s.raw_materials {
        if missing_only && r.deficit == 0 {
            continue;
        }
        raw_n += 1;
        let right = if r.deficit == 0 {
            format!("{}/{}", r.have, r.need)
        } else {
            format!("{}/{} (-{})", r.have, r.need, r.deficit)
        };
        let tone = if r.deficit == 0 { GOOD } else { WARN };
        rows.push(FlatRow::Item(
            r.item_key.clone(),
            key_display_name(&r.item_key),
            right,
            tone,
        ));
    }
    if raw_n == 0 {
        rows.push(FlatRow::Banner(tr("ui.bom.empty"), TEXT_DIM));
    }
    if !s.catalysts.is_empty() {
        rows.push(FlatRow::Section(tr("ui.bom.section.catalysts")));
        for c in &s.catalysts {
            let t = if c.missing { WARN } else { GOOD };
            let v = format!("{}/{}", c.have.min(1), c.required);
            rows.push(FlatRow::Item(
                c.item_key.clone(),
                key_display_name(&c.item_key),
                v,
                t,
            ));
        }
    }
    if !s.durability_costs.is_empty() {
        rows.push(FlatRow::Section(tr("ui.bom.section.tools")));
        for d in &s.durability_costs {
            let t = if d.insufficient { WARN } else { ENERGY };
            let v = format!("-{} ({})", d.wear_needed, d.remaining_have);
            rows.push(FlatRow::Item(
                d.tool_key.clone(),
                key_display_name(&d.tool_key),
                v,
                t,
            ));
        }
    }
    if !s.leftovers.is_empty() {
        rows.push(FlatRow::Section(tr("ui.bom.section.leftovers")));
        for l in &s.leftovers {
            let v = format!("+{}", l.count);
            rows.push(FlatRow::Item(
                l.item_key.clone(),
                key_display_name(&l.item_key),
                v,
                ACCENT,
            ));
        }
    }
    if !s.remainders.is_empty() {
        rows.push(FlatRow::Section(tr("ui.bom.section.remainders")));
        for r in &s.remainders {
            let v = format!("×{}", r.count);
            rows.push(FlatRow::Item(
                r.item_key.clone(),
                key_display_name(&r.item_key),
                v,
                TEXT_DIM,
            ));
        }
    }
    rows
}
