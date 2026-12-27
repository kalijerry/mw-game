//! 量子机控制柜的页面：塔差什么、热量和出错率、下一道题要多久，和选题、选纠错距离的按钮。

use super::{page as blank, text};
use crate::site_page::{SiteAction, SitePage, SiteValue};
use mw_mod_quantum::{
    Block, Distance, Machine, QuantumReading, Task, CABINETS, INSTALLED, POWER, TAPE,
};

pub(in crate::site_page) fn is_block(block: &str) -> bool {
    CABINETS.iter().any(|(name, _)| *name == block)
}

fn state(r: &QuantumReading) -> &'static str {
    match r.wait {
        None if r.runner.calibrating > 0 => "q_calibrating",
        None => "running",
        Some(Block::Tape) if r.full => "q_full",
        Some(Block::Stages) => "q_stages",
        Some(Block::Mount) => "q_mount",
        Some(Block::Helium) => "q_helium",
        Some(Block::Chips) if r.rig.machine == Machine::Special => "q_odd_chips",
        Some(Block::Chips) => "q_chips",
        Some(Block::Lines) => "q_lines",
        Some(Block::Cooling) => "q_cooling",
        Some(Block::Warm) => "q_warm",
        Some(Block::TooFew) => "q_too_few",
        Some(Block::TooLong) => "q_too_long",
        Some(Block::Unsuited) => "q_unsuited",
        Some(Block::Tape) => "q_tape",
        Some(Block::Power) => "q_power",
    }
}

fn task(t: Task) -> &'static str {
    ["q_ratio", "q_route", "q_schedule", "q_topic"][t as usize]
}

fn word(p: &mut SitePage, row: &'static str, value: &'static str) {
    p.rows.push((row.into(), SiteValue::Key(value.into())));
}

fn button(key: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 千分比写成带一位小数的百分数。
fn percent(permille: u64) -> String {
    format!("{}.{}%", permille / 10, permille % 10)
}

/// 控制柜的页面。
pub fn quantum_page(r: &QuantumReading) -> SitePage {
    let (rig, run) = (&r.rig, &r.runner);
    let general = rig.machine == Machine::General;
    let kind = ["quantum_cabinet", "quantum_annealer"][rig.machine as usize];
    let mut p = blank(kind, state(r));
    if let Some(now) = run.running {
        word(&mut p, "q_running", task(now));
        text(&mut p, "q_left", run.left.to_string());
    }
    word(&mut p, "q_next", task(run.task));
    if general {
        text(&mut p, "q_distance", run.distance.value().to_string());
    }
    if let Some(plan) = r.plan {
        text(&mut p, "q_secs", plan.secs.to_string());
        if general {
            let need = run.task.width();
            text(&mut p, "q_logical", format!("{} / {need}", plan.logical));
            text(&mut p, "q_pieces", plan.pieces.to_string());
        }
        let tries = format!("{}.{:02}", plan.tries / 1_000, plan.tries % 1_000 / 10);
        text(&mut p, "q_tries", tries);
    }
    let need = rig.machine.stages();
    text(&mut p, "q_stage_count", format!("{} / {need}", rig.stages));
    text(&mut p, "q_mount_count", rig.mounts.to_string());
    text(&mut p, "q_helium_count", format!("{} / {need}", rig.helium));
    text(&mut p, "q_cold", percent(rig.cold.min(1_000)));
    if let (true, Ok(s)) = (general, rig.state()) {
        text(&mut p, "q_heat", format!("{} / {}", s.heat, s.cap));
        text(&mut p, "q_physical", s.physical.to_string());
        text(&mut p, "q_error", s.error.to_string());
    }
    text(
        &mut p,
        "q_noise",
        format!("{} / {}", rig.shields, rig.noisy * 2),
    );
    if run.calibrating > 0 {
        text(&mut p, "q_calibration", run.calibrating.to_string());
    }
    if r.route_left > 0 {
        text(&mut p, "q_route_left", (r.route_left / 60_000).to_string());
    }
    if r.schedule_left > 0 {
        let left = r.schedule_left / 60_000;
        text(&mut p, "q_schedule_left", left.to_string());
    }
    text(&mut p, "q_demand", POWER[rig.machine as usize].to_string());
    text(&mut p, "endgame_batches", run.made.to_string());
    for (i, t) in Task::ALL.into_iter().enumerate() {
        if run.clone().set_task(rig.machine, t) {
            p.actions.push(button(format!("quantum_task:{i}")));
        }
    }
    for (i, d) in Distance::ALL.into_iter().enumerate() {
        if general && d != run.distance {
            p.actions.push(button(format!("quantum_distance:{i}")));
        }
    }
    let [pairs, odds, lines, muxed, helium] = INSTALLED;
    let eats: &[&str] = match rig.machine {
        Machine::General => &[pairs, lines, muxed, helium, TAPE],
        Machine::Special => &[odds, helium, TAPE],
    };
    for item in eats {
        p.add_put(item, 1);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_quantum::{Rig, Runner};

    fn reading(rig: Rig, wait: Option<Block>) -> QuantumReading {
        let runner = Runner::default();
        QuantumReading {
            rig,
            runner,
            wait,
            full: false,
            plan: mw_mod_quantum::plan(&rig, runner.task, runner.distance).ok(),
            tapes: 0,
            route_left: 90_000,
            schedule_left: 90_000,
        }
    }

    fn tower(machine: Machine) -> Rig {
        Rig {
            machine,
            stages: 4,
            mounts: 2,
            pairs: 4,
            odds: 4,
            lines: 4,
            muxed: 2,
            helium: 4,
            cold: 1_000,
            noisy: 1,
            shields: 2,
            powered: true,
        }
    }

    #[test]
    fn a_general_cabinet_shows_heat_errors_and_what_comes_next() {
        let p = quantum_page(&reading(tower(Machine::General), None));
        let of = |k: &str| p.rows.iter().find(|r| r.0 == k).map(|r| r.1.clone());
        let words = |s: &str| Some(SiteValue::Text(s.into()));
        // 四对芯片 40，四束普通线 120，两束复用线 70。
        assert_eq!(of("q_heat"), words("230 / 400"));
        assert_eq!(of("q_physical"), words("400"));
        assert_eq!(of("q_logical"), words("22 / 20"));
        assert_eq!(of("q_noise"), words("2 / 2"));
        assert_eq!(of("q_route_left"), words("1"));
        let keys: Vec<_> = p.actions.iter().map(|a| a.key.as_ref()).collect();
        assert_eq!(
            keys[..3],
            ["quantum_task:1", "quantum_task:2", "quantum_task:3"]
        );
        assert_eq!(keys[3..5], ["quantum_distance:1", "quantum_distance:2"]);
    }

    /// 手持右键和窗口都按页面上的投料按钮认料，少一样就放不进去。
    #[test]
    fn each_cabinet_takes_only_what_it_uses() {
        let puts = |machine| {
            let p = quantum_page(&reading(tower(machine), None));
            let keys = p.actions.iter();
            let puts = keys.filter_map(|a| crate::parse_put(&a.key));
            puts.map(|(k, _)| k.to_owned()).collect::<Vec<_>>()
        };
        let [pairs, odds, lines, muxed, helium] = INSTALLED;
        assert_eq!(puts(Machine::General), [pairs, lines, muxed, helium, TAPE]);
        assert_eq!(puts(Machine::Special), [odds, helium, TAPE]);
    }

    /// 每种状态、行和按钮在两份语言表里都有字，否则窗口只显示键名。
    #[test]
    fn every_state_row_and_button_has_words() {
        let waits = [
            Block::Stages,
            Block::Mount,
            Block::Helium,
            Block::Chips,
            Block::Lines,
            Block::Cooling,
            Block::Warm,
            Block::TooFew,
            Block::TooLong,
            Block::Unsuited,
            Block::Tape,
            Block::Power,
        ];
        let mut all: Vec<_> = Vec::new();
        for machine in [Machine::General, Machine::Special] {
            all.extend(waits.map(|w| reading(tower(machine), Some(w))));
            let mut r = reading(tower(machine), None);
            (r.runner.calibrating, r.runner.left) = (5, 5);
            for t in Task::ALL {
                (r.runner.running, r.runner.task) = (Some(t), t);
                all.push(r);
            }
            r.wait = Some(Block::Tape);
            r.full = true;
            all.push(r);
        }
        for lang in [
            include_str!("../../../../../assets/packs/default/lang/zh_cn.txt"),
            include_str!("../../../../../assets/packs/default/lang/en_us.txt"),
        ] {
            let has = |key: String| {
                let line = format!("{key} = ");
                assert!(lang.lines().any(|l| l.starts_with(&line)), "缺 {line}");
            };
            for p in all.iter().map(quantum_page) {
                has(format!("ui.site.title.{}", p.kind));
                for (key, value) in &p.rows {
                    has(format!("ui.site.row.{key}"));
                    if let SiteValue::Key(word) = value {
                        has(format!("ui.site.value.{word}"));
                    }
                }
                for a in &p.actions {
                    if a.key.starts_with("quantum_") {
                        has(format!("ui.site.act.{}", a.key));
                    }
                }
            }
        }
    }
}
