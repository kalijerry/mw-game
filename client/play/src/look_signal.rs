//! 信号电路方块的准星探测行：显示实时 0–15 模拟强度状态、铜灯氧化亮度、振动频率/选频与触发规则。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use mw_circuit::{Gate, Look, Piece, Switch, COPPER_BULB_TIERS};
use mw_world::BlockPos;

fn inferred_level(piece: Piece) -> Option<u8> {
    match piece {
        Piece::SignalBlock => Some(15),
        Piece::Switch(_, true) => Some(15),
        Piece::Switch(_, false) => Some(0),
        Piece::CopperBulb { tier, lit } => {
            let b = COPPER_BULB_TIERS[usize::from(tier) % COPPER_BULB_TIERS.len()].1;
            Some(if lit { b } else { 0 })
        }
        Piece::Lamp(Look::On) | Piece::Gate(_, Look::On, _) => Some(15),
        Piece::Lamp(Look::Off) | Piece::Gate(_, Look::Off, _) => Some(0),
        Piece::ExtraPlate { on: true, .. }
        | Piece::TripwireHook { on: true, .. }
        | Piece::Tripwire { on: true }
        | Piece::VibrationSensor { on: true }
        | Piece::TunedVibrationSensor { on: true, .. } => Some(15),
        Piece::ExtraPlate { on: false, .. }
        | Piece::TripwireHook { on: false, .. }
        | Piece::Tripwire { on: false }
        | Piece::VibrationSensor { on: false }
        | Piece::TunedVibrationSensor { on: false, .. } => Some(0),
        _ => None,
    }
}

/// 格式化 `id` 对应信号方块的准星/F3 探测摘要。
pub(crate) fn probe_lines_for(id: &str) -> Vec<LookLine> {
    let Some(piece) = Piece::parse(id) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if let Some(level) = inferred_level(piece) {
        let level_s = level.to_string();
        lines.push(LookLine::brief(crate::i18n::tr_args(
            "play.signal.level",
            &[("level", &level_s)],
        )));
    }
    match piece {
        Piece::Gate(Gate::Compare, _, _) => {
            let mode = crate::i18n::tr("play.signal.mode_compare");
            lines.push(LookLine::brief(crate::i18n::tr_args(
                "play.signal.compare_mode",
                &[("mode", &mode)],
            )));
        }
        Piece::Gate(Gate::Subtract, _, _) => {
            let mode = crate::i18n::tr("play.signal.mode_subtract");
            lines.push(LookLine::brief(crate::i18n::tr_args(
                "play.signal.compare_mode",
                &[("mode", &mode)],
            )));
        }
        Piece::CopperBulb { tier, lit } => {
            let state = crate::i18n::tr(if lit {
                "play.signal.bulb_on"
            } else {
                "play.signal.bulb_off"
            });
            let light = if lit {
                COPPER_BULB_TIERS[usize::from(tier) % COPPER_BULB_TIERS.len()].1
            } else {
                0
            }
            .to_string();
            lines.push(LookLine::brief(crate::i18n::tr_args(
                "play.signal.bulb_state",
                &[("state", &state), ("light", &light)],
            )));
        }
        Piece::VibrationSensor { .. } => {
            lines.push(LookLine::brief(crate::i18n::tr(
                "play.signal.vibration_radius",
            )));
        }
        Piece::TunedVibrationSensor { .. } => {
            lines.push(LookLine::brief(crate::i18n::tr(
                "play.signal.vibration_tuned",
            )));
        }
        Piece::TripwireHook { .. } | Piece::Tripwire { .. } => {
            lines.push(LookLine::brief(crate::i18n::tr(
                "play.signal.tripwire_span",
            )));
        }
        Piece::IronDoor { .. } | Piece::IronTrapdoor { .. } => {
            lines.push(LookLine::brief(crate::i18n::tr("play.signal.signal_only")));
        }
        Piece::TrappedChest => {
            lines.push(LookLine::brief(crate::i18n::tr(
                "play.signal.trapped_chest",
            )));
        }
        Piece::ResonanceCrystal => {
            lines.push(LookLine::brief(crate::i18n::tr(
                "play.signal.resonance_crystal",
            )));
        }
        Piece::Wire(_) | Piece::Switch(Switch::Plate, _) => {}
        _ => {}
    }
    lines
}

impl VoxelGame {
    /// 准星指向信号方块时给出的实时强度/频段/控制提示行。
    pub(crate) fn signal_look_lines(&self, _pos: BlockPos, id: &str) -> Vec<LookLine> {
        probe_lines_for(id)
    }

    /// 供 F3 面板使用的单行信号强度与振动频段摘要。
    pub fn signal_debug_info(&self, id: &str) -> Option<(u8, String)> {
        let piece = Piece::parse(id)?;
        let level = inferred_level(piece).unwrap_or(0);
        let detail = match piece {
            Piece::VibrationSensor { .. } => crate::i18n::tr("play.signal.vibration_radius"),
            Piece::TunedVibrationSensor { .. } => crate::i18n::tr("play.signal.vibration_tuned"),
            Piece::CopperBulb { tier, lit } => {
                let state = crate::i18n::tr(if lit {
                    "play.signal.bulb_on"
                } else {
                    "play.signal.bulb_off"
                });
                let light = if lit {
                    COPPER_BULB_TIERS[usize::from(tier) % COPPER_BULB_TIERS.len()].1
                } else {
                    0
                }
                .to_string();
                crate::i18n::tr_args(
                    "play.signal.bulb_state",
                    &[("state", &state), ("light", &light)],
                )
            }
            Piece::TripwireHook { .. } | Piece::Tripwire { .. } => {
                crate::i18n::tr("play.signal.tripwire_span")
            }
            Piece::Gate(Gate::Compare, _, _) => crate::i18n::tr("play.signal.mode_compare"),
            Piece::Gate(Gate::Subtract, _, _) => crate::i18n::tr("play.signal.mode_subtract"),
            _ => id.to_owned(),
        };
        Some((level, detail))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_reports_bulb_tiers_vibration_and_signal_block() {
        let bulb = probe_lines_for("base:copper_bulb_oxidized_on");
        assert!(bulb.iter().any(|l| l.text.contains("4")));
        let vib = probe_lines_for("base:tuned_vibration_sensor");
        assert!(!vib.is_empty());
        let sb = probe_lines_for("base:signal_block");
        assert!(sb.iter().any(|l| l.text.contains("15")));
        assert!(probe_lines_for("base:stone").is_empty());
    }
}
