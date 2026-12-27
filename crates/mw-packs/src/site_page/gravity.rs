//! 引力压机的页面：在压哪一级、走到第几段、约束够不够、环还能用几批，和换级、复位按钮。

use super::endgame::{page as blank, text};
use super::{SiteAction, SitePage};
use mw_mod_endgame_site::{
    Grade, GravityReading, GravityWait, Phase, Press, GRAVITY_CHARGES, GRAVITY_RINGS, RING_LIFE,
    STAGES,
};

/// 状态词。断场时单独说，玩家要在失稳前补电或补锚桩。
fn state(r: &GravityReading) -> &'static str {
    match (r.press.phase, r.wait) {
        (Phase::Halted, _) => "gravity_halted",
        (Phase::Venting { .. }, _) => "gravity_venting",
        (Phase::Pressing { grade, .. }, _) if r.strength < grade.strength() => "gravity_field_lost",
        (Phase::Pressing { .. }, _) if !r.powered => "gravity_power_lost",
        (Phase::Pressing { .. }, _) => "running",
        (Phase::Idle, Some(GravityWait::OutputFull)) => "gravity_output_full",
        (Phase::Idle, Some(GravityWait::Field { .. })) => "gravity_field_weak",
        (Phase::Idle, Some(GravityWait::Ring)) => "gravity_ring",
        (Phase::Idle, Some(GravityWait::Items)) => "gravity_items",
        (Phase::Idle, Some(GravityWait::Power)) => "gravity_power",
        (Phase::Idle, None) => "idle",
    }
}

fn button(key: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

pub(super) fn page(r: &GravityReading) -> SitePage {
    let press = &r.press;
    let mut p = blank("gravity_press", state(r));
    text(&mut p, "gravity_grade", press.grade.number().to_string());
    // 在压的那一批按开工时锁定的等级核对，换级只管下一批。
    let working = match press.phase {
        Phase::Pressing { grade, .. } => grade,
        _ => press.grade,
    };
    text(
        &mut p,
        "gravity_strength",
        format!("{} / {}", r.strength, working.strength()),
    );
    if r.neighbours > 0 {
        text(&mut p, "gravity_neighbours", r.neighbours.to_string());
    }
    match press.phase {
        Phase::Pressing { stage, .. } => {
            text(&mut p, "gravity_stage", format!("{} / {STAGES}", stage + 1));
            text(&mut p, "gravity_demand", press.demand().to_string());
        }
        Phase::Venting { left_ms } => {
            text(&mut p, "gravity_vent", left_ms.div_ceil(1_000).to_string());
        }
        Phase::Idle | Phase::Halted => {}
    }
    // 断场余量按十分之一秒给，三秒的窗口才看得出变化。
    let limit = Press::strain_limit(r.buffered);
    let left = limit.saturating_sub(press.strain_ms);
    text(
        &mut p,
        "gravity_margin",
        format!(
            "{}.{} / {}",
            left / 1_000,
            left % 1_000 / 100,
            limit / 1_000
        ),
    );
    if let Some(ring) = press.ring {
        let life = format!("{} / {RING_LIFE}", ring.life);
        text(
            &mut p,
            "gravity_ring_grade",
            ring.grade.number().to_string(),
        );
        text(&mut p, "gravity_ring_life", life);
    }
    text(&mut p, "endgame_batches", press.made.to_string());
    if press.phase == Phase::Halted {
        p.actions.push(button("gravity_reset".into()));
    }
    let others = Grade::ALL.into_iter().filter(|g| *g != press.grade);
    p.actions
        .extend(others.map(|g| button(format!("gravity_grade:{}", g.number()))));
    // 高级环也能压低级料，所以这一级往上的环都列。
    let at = press.grade as usize;
    for ring in &GRAVITY_RINGS[at..] {
        p.add_put(ring, 1);
    }
    for &(item, n) in GRAVITY_CHARGES[at].0 {
        p.add_put(item, n);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SiteValue;
    use mw_mod_endgame_site::Ring;

    fn reading(phase: Phase, wait: Option<GravityWait>) -> GravityReading {
        GravityReading {
            press: Press {
                grade: Grade::Two,
                phase,
                ring: Some(Ring {
                    grade: Grade::Two,
                    life: 5,
                }),
                strain_ms: 1_250,
                collapses: 0,
                made: 7,
            },
            strength: 3,
            neighbours: 1,
            buffered: false,
            wait,
            powered: true,
        }
    }

    #[test]
    fn a_running_press_shows_its_stage_draw_and_margin() {
        let p = page(&reading(
            Phase::Pressing {
                grade: Grade::Two,
                stage: 4,
                at_ms: 10,
            },
            None,
        ));
        let of = |k: &str| p.rows.iter().find(|r| r.0 == k).map(|r| r.1.clone());
        let words = |s: &str| Some(SiteValue::Text(s.into()));
        assert_eq!(of("endgame_state"), Some(SiteValue::Key("running".into())));
        assert_eq!(of("gravity_stage"), words("5 / 10"));
        assert_eq!(of("gravity_demand"), words("600"));
        assert_eq!(of("gravity_margin"), words("1.7 / 3"));
        assert_eq!(of("gravity_ring_life"), words("5 / 8"));
        let keys: Vec<_> = p.actions.iter().map(|a| a.key.as_ref()).collect();
        assert_eq!(
            keys,
            [
                "gravity_grade:1",
                "gravity_grade:3",
                "put:confinement_ring_t2:1",
                "put:confinement_ring_t3:1",
                "put:degenerate_matter:2",
                "put:stellar_particle:1",
            ]
        );
    }

    /// 每种状态、行和按钮在两份语言表里都有字，否则窗口只显示键名。
    #[test]
    fn every_state_row_and_button_has_words() {
        let pressing = Phase::Pressing {
            grade: Grade::Three,
            stage: 0,
            at_ms: 0,
        };
        let mut all = vec![
            reading(Phase::Halted, None),
            reading(Phase::Venting { left_ms: 1 }, None),
            reading(pressing, None),
            reading(Phase::Idle, None),
        ];
        let mut dark = reading(pressing, None);
        (dark.strength, dark.powered) = (4, false);
        all.push(dark);
        let waits = [
            GravityWait::OutputFull,
            GravityWait::Field { need: 3, have: 1 },
            GravityWait::Ring,
            GravityWait::Items,
            GravityWait::Power,
        ];
        all.extend(waits.map(|w| reading(Phase::Idle, Some(w))));
        for lang in [
            include_str!("../../../../assets/packs/default/lang/zh_cn.txt"),
            include_str!("../../../../assets/packs/default/lang/en_us.txt"),
        ] {
            let has = |key: String| {
                let line = format!("{key} = ");
                assert!(lang.lines().any(|l| l.starts_with(&line)), "缺 {line}");
            };
            has("ui.site.title.gravity_press".into());
            (1..=3).for_each(|n| has(format!("ui.site.act.gravity_grade:{n}")));
            for p in all.iter().map(page) {
                for (key, value) in &p.rows {
                    has(format!("ui.site.row.{key}"));
                    if let SiteValue::Key(word) = value {
                        has(format!("ui.site.value.{word}"));
                    }
                }
                p.actions
                    .iter()
                    .filter(|a| crate::parse_put(&a.key).is_none())
                    .for_each(|a| has(format!("ui.site.act.{}", a.key)));
            }
        }
    }
}
