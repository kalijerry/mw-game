//! 工艺多方块控制器窗口的文字行：层数、工位数、停工原因、缺错块坐标清单与各口内容。

use super::fluid_text;
use mw_factory_host::{MachineWindow, ASSEMBLY_MISSING, ASSEMBLY_OCCUPIED, ASSEMBLY_OUTPUT_SPACE};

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
    let stall_key = match p.stall {
        1 => Some("play.process.stall.unformed"),
        2 => Some("play.process.stall.missing_supply"),
        3 => Some("play.process.stall.no_power_port"),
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
