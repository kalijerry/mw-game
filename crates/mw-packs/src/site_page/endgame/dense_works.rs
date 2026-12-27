//! 分级压机和约束烧结炉的页面：照眼下的条件会怎样，和选料、选压法、选取向的按钮。

use super::{page as blank, text};
use crate::site_page::{SiteAction, SitePage, SiteValue};
use mw_mod_dense::{
    Aim, DenseIds, DenseReading, FurnaceReading, Pace, PressReading, Verdict, Wait, FURNACE,
    FURNACE_POWER, MATERIALS, PRESS, PRESS_POWER, SLEEVE,
};

pub(in crate::site_page) fn is_block(block: &str) -> bool {
    [PRESS, FURNACE].contains(&block)
}

fn state(r: &DenseReading) -> &'static str {
    match r.wait {
        Some(Wait::Full) => "dw_full",
        Some(Wait::Powder) => "dw_powder",
        Some(Wait::Sleeve) => "dw_sleeve",
        Some(Wait::Oven) => "dw_oven",
        Some(Wait::Blank) => "dw_blank",
        Some(Wait::Unsuited) => "dw_unsuited",
        Some(Wait::Cooling) => "dw_cooling",
        Some(Wait::Power) => "dw_power",
        None => match &r.work {
            Ok(p) if p.job.is_some_and(|j| j.relieving()) => "dw_relieving",
            Err(f) if f.job.is_some_and(|j| j.realign > 0) => "dw_realigning",
            Err(f) if f.job.is_some_and(|j| j.repress > 0) => "dw_repressing",
            _ => "running",
        },
    }
}

fn word(p: &mut SitePage, row: &'static str, value: impl Into<String>) {
    p.rows
        .push((row.into(), SiteValue::Key(value.into().into())));
}

fn button(p: &mut SitePage, key: String) {
    p.actions.push(SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    });
}

fn aim(a: Aim) -> &'static str {
    ["dw_storage", "dw_bearing", "dw_thermal"][a as usize]
}

fn pick(on: bool, yes: &'static str, no: &'static str) -> &'static str {
    match on {
        true => yes,
        false => no,
    }
}

fn press(p: &mut SitePage, r: &PressReading) {
    let (set, material) = (&r.set, r.set.of());
    word(p, "dw_material", format!("dw_{}", material.key));
    word(p, "dw_grade", pick(set.ordinary, "dw_ordinary", "dw_clean"));
    text(p, "dw_need", format!("{} / {}", r.powder, set.powder()));
    text(p, "dw_sleeves", r.sleeves.to_string());
    let slow = set.pace == Pace::Slow;
    word(p, "dw_pace", pick(slow, "dw_slow", "dw_fast"));
    word(
        p,
        "dw_relief",
        pick(set.skip_relief, "dw_relief_off", "dw_relief_on"),
    );
    text(p, "dw_ovens", r.rig.ovens.to_string());
    word(
        p,
        "dw_field",
        pick(r.rig.field, "dw_field_on", "dw_field_off"),
    );
    if let Some(job) = &r.job {
        text(
            p,
            "dw_stage",
            format!("{} / {}", job.stage, job.pace.stages()),
        );
        text(p, "dw_stress", job.stress.to_string());
        text(p, "dw_left", job.left.to_string());
    }
    if let Some(plan) = &r.plan {
        match plan.cracks {
            Some(stage) => text(p, "dw_cracks", stage.to_string()),
            None => word(p, "dw_outcome", "dw_ok"),
        }
        text(p, "dw_peak", format!("{} / {}", plan.peak, r.rig.limit()));
        if r.job.is_none() {
            text(p, "dw_secs", plan.secs.to_string());
        }
    }
    text(p, "dw_demand", PRESS_POWER.to_string());
    for key in ["dense_powder", "dense_pace", "dense_relief"] {
        button(p, key.into());
    }
    for i in (0..MATERIALS.len()).filter(|&i| i != usize::from(set.material)) {
        button(p, format!("dense_material:{i}"));
    }
    p.add_put(&DenseIds::powder(material, !set.ordinary), 64);
    p.add_put(SLEEVE, 1);
}

fn furnace(p: &mut SitePage, r: &FurnaceReading) {
    word(p, "dw_aim", aim(r.aim));
    if let Some(job) = &r.job {
        let material = MATERIALS[usize::from(job.material)].key;
        word(p, "dw_baking", format!("dw_{material}"));
        text(p, "dw_left", job.left(&r.rig).to_string());
    }
    let cold = r.rig.cold.min(1_000);
    text(p, "dw_cold", format!("{}.{}%", cold / 10, cold % 10));
    word(
        p,
        "dw_field",
        pick(r.rig.field, "dw_field_on", "dw_field_off"),
    );
    let near = format!("{} / {}", r.rig.sensitive, r.rig.shields);
    text(p, "dw_near", near);
    if r.rig.cooled() {
        text(p, "dw_defects", format!("{} / 15 / 40", r.rig.defects()));
        let verdict = match r.rig.verdict() {
            Verdict::Pass => "dw_pass",
            Verdict::Repress => "dw_repress",
            Verdict::Scrap => "dw_scrap",
        };
        word(p, "dw_outcome", verdict);
    }
    let demand = FURNACE_POWER[usize::from(r.rig.field)];
    text(p, "dw_demand", demand.to_string());
    for (i, a) in Aim::ALL.into_iter().enumerate() {
        if a != r.aim {
            button(p, format!("dense_aim:{i}"));
        }
    }
    for m in MATERIALS.iter().filter(|m| m.takes(r.aim)) {
        p.add_put(&DenseIds::blank(m), 1);
    }
}

/// 两种设备的页面。
pub fn dense_works_page(r: &DenseReading) -> SitePage {
    let kind = pick(r.work.is_ok(), "dense_press", "constraint_furnace");
    let mut p = blank(kind, state(r));
    match &r.work {
        Ok(reading) => press(&mut p, reading),
        Err(reading) => furnace(&mut p, reading),
    }
    text(&mut p, "endgame_batches", r.made.to_string());
    p
}

#[cfg(test)]
mod tests;
