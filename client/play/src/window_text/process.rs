//! 工艺多方块控制器窗口的文字行：层数、工位数、停工原因、缺错块坐标清单与各口内容。

use super::fluid_text;
use mw_factory_host::{
    MachineWindow, WindowState, ASSEMBLY_MISSING, ASSEMBLY_OCCUPIED, ASSEMBLY_OUTPUT_SPACE,
};

fn assembly_line(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> Option<String> {
    let stage = w.reason_item.as_str();
    let line = match w.reason {
        ASSEMBLY_MISSING => {
            let missing = w.missing.first()?;
            let name = item(&missing.key);
            let short = missing.need.saturating_sub(missing.have).to_string();
            crate::i18n::tr_args(
                "play.assembly.wait.missing",
                &[("stage", stage), ("item", &name), ("short", &short)],
            )
        }
        ASSEMBLY_OCCUPIED => {
            crate::i18n::tr_args("play.assembly.wait.occupied", &[("stage", stage)])
        }
        ASSEMBLY_OUTPUT_SPACE => crate::i18n::tr("play.assembly.wait.output_space"),
        _ => return None,
    };
    Some(line)
}

fn port_key(kind: u8) -> &'static str {
    match kind {
        0 => "play.process.port.item_in",
        1 => "play.process.port.item_out",
        2 => "play.process.port.fluid_in",
        3 => "play.process.port.fluid_out",
        4 => "play.process.port.power",
        5 => "play.process.port.supply",
        _ => "play.process.port.exhaust",
    }
}

/// 工艺结构控制器的附加读数行；普通机器为空。
pub fn process_lines(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> Vec<String> {
    let Some(p) = &w.process else {
        return Vec::new();
    };
    let layers = p.segments.to_string();
    let slots = p.slots.to_string();
    let head_key = if p.formed {
        "play.process.layers_formed"
    } else {
        "play.process.layers_broken"
    };
    let mut lines = vec![crate::i18n::tr_args(
        head_key,
        &[("layers", &layers), ("slots", &slots)],
    )];
    let show_next_batch = p.formed && p.stall == 0;
    let return_blocked = show_next_batch
        && w.state == WindowState::Running
        && w.reason == MachineWindow::PARTICLE_ARRAY_RETURN_BLOCKED
        && !w.reason_item.is_empty();
    if let Some(running) = p.particle_array_running_cells {
        lines.push(crate::i18n::tr_args(
            "play.particle_array.running_cells",
            &[("running", &running.to_string()), ("max", &slots)],
        ));
        if show_next_batch && u32::from(running) < p.slots {
            particle_array_fluid_lines(w, return_blocked, &mut lines);
        }
    }
    if return_blocked {
        lines.push(particle_array_return_line(&w.reason_item));
    }
    let stall_key = match p.stall {
        1 => Some("play.process.stall.unformed"),
        2 => Some("play.process.stall.missing_supply"),
        3 => Some("play.process.stall.no_power_port"),
        4 => Some("play.process.stall.missing_survey"),
        5 => Some("play.process.stall.reactor_coil"),
        6 => Some("play.process.stall.reactor_heating"),
        7 => Some("play.process.stall.reactor_catalyst"),
        _ => None,
    };
    if let Some(key) = stall_key {
        lines.push(crate::i18n::tr(key));
    } else if p.formed {
        lines.extend(assembly_line(w, item));
    }
    if p.supply_buf > 0 {
        let n = p.supply_buf.to_string();
        lines.push(crate::i18n::tr_args(
            "play.process.supply_buf",
            &[("n", &n)],
        ));
    }
    for issue in &p.issues {
        let [x, y, z] = issue.pos.map(|v| v.to_string());
        let expected = item(issue.expected.trim_start_matches("base:"));
        if issue.found.is_empty() {
            lines.push(crate::i18n::tr_args(
                "play.process.issue.missing",
                &[("x", &x), ("y", &y), ("z", &z), ("expected", &expected)],
            ));
        } else {
            let found = item(issue.found.trim_start_matches("base:"));
            lines.push(crate::i18n::tr_args(
                "play.process.issue.wrong",
                &[
                    ("x", &x),
                    ("y", &y),
                    ("z", &z),
                    ("expected", &expected),
                    ("found", &found),
                ],
            ));
        }
    }
    for port in &p.ports {
        let [x, y, z] = port.pos.map(|v| v.to_string());
        let index = port.index.to_string();
        let contents = if port.kind == 4 {
            let key = if !p.formed {
                "play.process.port.paused"
            } else if p.stall == 3 {
                "play.process.port.unlinked"
            } else {
                "play.process.port.powered"
            };
            crate::i18n::tr(key)
        } else if port.contents.is_empty() {
            crate::i18n::tr("play.process.port.empty")
        } else {
            port.contents
                .iter()
                .map(|(k, n, is_fluid)| {
                    if *is_fluid {
                        format!("{} {n}mL", fluid_text(k))
                    } else {
                        format!("{} ×{n}", item(k))
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        if p.fractionation_outlet_blocked(port) {
            let layer = (u32::from(port.index) + 1).to_string();
            let key = if u32::from(port.index) == p.segments {
                "play.fractionation_tower.residue_blocked"
            } else {
                "play.fractionation_tower.layer_blocked"
            };
            lines.push(crate::i18n::tr_args(
                key,
                &[
                    ("layer", &layer),
                    ("x", &x),
                    ("y", &y),
                    ("z", &z),
                    ("contents", &contents),
                ],
            ));
            continue;
        }
        lines.push(crate::i18n::tr_args(
            port_key(port.kind),
            &[
                ("index", &index),
                ("x", &x),
                ("y", &y),
                ("z", &z),
                ("contents", &contents),
            ],
        ));
    }
    lines
}

fn particle_array_return_line(fluid: &str) -> String {
    crate::i18n::tr_args(
        "play.particle_array.return_blocked",
        &[("name", &fluid_text(fluid))],
    )
}

fn particle_array_fluid_lines(w: &MachineWindow, return_blocked: bool, lines: &mut Vec<String>) {
    let recipe = match (w.choice, w.recipes.as_slice()) {
        (Some(id), recipes) => recipes.iter().find(|r| r.id == id),
        (None, [recipe]) if !w.must_pick => Some(recipe),
        _ => None,
    };
    let Some(recipe) = recipe else {
        return;
    };
    let ([(coolant, coolant_ml)], [(return_fluid, return_ml)]) = (
        recipe.fluid_inputs.as_slice(),
        recipe.fluid_outputs.as_slice(),
    ) else {
        return;
    };
    if coolant.is_empty() || return_fluid.is_empty() {
        return;
    }
    let [intake, outlet] = w.tanks.as_slice() else {
        return;
    };
    if intake.output || !outlet.output {
        return;
    }

    if intake.amount == 0 || !intake.fluid.is_empty() {
        let available = if intake.fluid == coolant.as_str() {
            intake.amount
        } else {
            0
        };
        let missing = coolant_ml.saturating_sub(available);
        if missing > 0 {
            lines.push(crate::i18n::tr_args(
                "play.particle_array.coolant_short",
                &[("name", &fluid_text(coolant)), ("ml", &missing.to_string())],
            ));
        }
    }

    if return_blocked {
        return;
    }
    // 罐体剩余容积是可用空间的上限，可用来确认没有预留读数时的物理堵塞。
    let incompatible =
        outlet.amount > 0 && !outlet.fluid.is_empty() && outlet.fluid != return_fluid.as_str();
    let blocked =
        w.state == WindowState::Idle && w.reason == 5 && w.reason_item == return_fluid.as_str();
    if incompatible || blocked || outlet.capacity.saturating_sub(outlet.amount) < *return_ml {
        lines.push(particle_array_return_line(return_fluid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_factory_host::{PowerFeed, ProcessPortRow, ProcessWindow, WindowState};

    fn win(formed: bool, stall: u8) -> MachineWindow {
        MachineWindow {
            rev: 1,
            state: WindowState::Idle,
            reason: 0,
            reason_item: String::new(),
            missing: Vec::new(),
            progress: (0, 0),
            energy: 0,
            inputs: Vec::new(),
            outputs: Vec::new(),
            generator: None,
            recipes: Vec::new(),
            choice: None,
            must_pick: false,
            valve: None,
            meter: None,
            outages: None,
            pumped: None,
            feed: PowerFeed::Unneeded,
            faces: 0,
            tanks: Vec::new(),
            page: Vec::new(),
            process: Some(ProcessWindow {
                formed,
                segments: 3,
                slots: 1,
                particle_array_running_cells: None,
                stall,
                issues: Vec::new(),
                ports: vec![ProcessPortRow {
                    kind: 4,
                    index: 0,
                    pos: [0, 0, 1],
                    contents: Vec::new(),
                }],
                supply_buf: 0,
            }),
        }
    }

    #[test]
    fn energy_port_text_tracks_formed_and_stall_state() {
        let ok = process_lines(&win(true, 0), &|k| k.to_owned());
        assert!(ok
            .iter()
            .any(|l| l.contains(&crate::i18n::tr("play.process.port.powered"))));
        let unlinked = process_lines(&win(true, 3), &|k| k.to_owned());
        assert!(unlinked
            .iter()
            .any(|l| l.contains(&crate::i18n::tr("play.process.port.unlinked"))));
        let broken = process_lines(&win(false, 1), &|k| k.to_owned());
        assert!(broken
            .iter()
            .any(|l| l.contains(&crate::i18n::tr("play.process.port.paused"))));
    }
}
