//! 从 `piece` 拆出：`name`、`parse`、`part` 等。

use super::*;

/// 右键这一格后应换成的样子：拉杆换挡，按钮按下，有设置的元件换到下一种。
/// 其他方块（包括已经按下的按钮和由门规则管的木门）返回 `None`。
pub fn activate(piece: Piece) -> Option<Piece> {
    match piece {
        Piece::Switch(Switch::Lever, on) => Some(Piece::Switch(Switch::Lever, !on)),
        Piece::Switch(Switch::Button, false) => Some(Piece::Switch(Switch::Button, true)),
        Piece::Sensor(s) => s.cycled().map(Piece::Sensor),
        Piece::Gate(g, look, front) => g.cycled().map(|g| Piece::Gate(g, look, front)),
        _ => None,
    }
}

impl Piece {
    /// 方块全名。
    pub fn name(self) -> String {
        let look = |l: Look| LOOKS.iter().find(|x| x.0 == l).map_or("", |x| x.1);
        match self {
            Self::Wire(c) => format!("base:signal_wire{}", COLORS[usize::from(c)]),
            Self::Switch(s, on) => {
                let short = Switch::ALL.iter().find(|x| x.0 == s).map_or("", |x| x.1);
                format!("base:{short}{}", if on { "_on" } else { "" })
            }
            Self::Sensor(s) => {
                let short = Sensor::ALL.iter().find(|x| x.0 == s).map_or("", |x| x.1);
                format!("base:{short}")
            }
            Self::Lamp(l) => format!("base:signal_lamp{}", look(l)),
            Self::Indicator(t) => {
                let tone = Tone::ALL.iter().find(|x| x.0 == t).map_or("", |x| x.1);
                format!("base:indicator_lamp{tone}")
            }
            Self::Gate(g, l, f) => {
                let short = Gate::ALL.iter().find(|x| x.0 == g).map_or("", |x| x.1);
                format!("base:{short}{}{}", look(l), FACINGS[usize::from(f & 3)])
            }
            Self::Door { upper, open } => DOORS
                .iter()
                .find(|d| (d.1, d.2) == (upper, open))
                .map_or("", |d| d.0)
                .to_owned(),
            Self::Receiver(i) => RECEIVERS[usize::from(i)].to_owned(),
            Self::Chip { set, front } => format!(
                "base:signal_chip{}{}",
                if set { "_on" } else { "" },
                FACINGS[usize::from(front & 3)]
            ),
            Self::SignalBlock => crate::extra_blocks::SIGNAL_BLOCK.to_owned(),
            Self::CopperBulb { tier, lit } => {
                let (base, _) = COPPER_BULB_TIERS[usize::from(tier) % COPPER_BULB_TIERS.len()];
                format!("{base}{}", if lit { "_on" } else { "" })
            }
            Self::ExtraPlate { kind, on } => {
                let short = PlateKind::ALL
                    .iter()
                    .find(|x| x.0 == kind)
                    .map_or("pressure_plate_stone", |x| x.1);
                format!("base:{short}{}", if on { "_on" } else { "" })
            }
            Self::TripwireHook { on, front } => format!(
                "base:tripwire_hook{}{}",
                if on { "_on" } else { "" },
                FACINGS[usize::from(front & 3)]
            ),
            Self::Tripwire { on } => {
                if on {
                    "base:tripwire_on".to_owned()
                } else {
                    "base:tripwire".to_owned()
                }
            }
            Self::TrappedChest => crate::extra_blocks::TRAPPED_CHEST.to_owned(),
            Self::IronDoor { upper, open } => IRON_DOORS
                .iter()
                .find(|d| (d.1, d.2) == (upper, open))
                .map_or("", |d| d.0)
                .to_owned(),
            Self::IronTrapdoor { open } => {
                if open {
                    "base:iron_trapdoor_open".to_owned()
                } else {
                    "base:iron_trapdoor".to_owned()
                }
            }
            Self::VibrationSensor { on } => {
                if on {
                    "base:vibration_sensor_on".to_owned()
                } else {
                    "base:vibration_sensor".to_owned()
                }
            }
            Self::TunedVibrationSensor { on, front } => format!(
                "base:tuned_vibration_sensor{}{}",
                if on { "_on" } else { "" },
                FACINGS[usize::from(front & 3)]
            ),
            Self::ResonanceCrystal => crate::extra_blocks::RESONANCE_CRYSTAL.to_owned(),
            Self::Observer { on, front } => format!(
                "base:observer{}{}",
                if on { "_on" } else { "" },
                FACINGS6[usize::from(front) % FACINGS6.len()]
            ),
        }
    }

    /// 由方块全名认出种类。
    pub fn parse(name: &str) -> Option<Self> {
        Self::all().find(|p| p.name() == name)
    }

    /// 在电路核心里是哪种件。芯片要看装了什么，由 [`crate::Site`] 决定，这里是 `None`。
    pub(crate) fn part(self) -> Option<Part> {
        Some(match self {
            Self::Chip { .. } | Self::Tripwire { .. } | Self::ResonanceCrystal => return None,
            Self::Wire(color) => Part::Wire { color },
            Self::Switch(..)
            | Self::Sensor(_)
            | Self::SignalBlock
            | Self::ExtraPlate { .. }
            | Self::TripwireHook { .. }
            | Self::TrappedChest
            | Self::VibrationSensor { .. }
            | Self::TunedVibrationSensor { .. } => Part::Source,
            Self::Lamp(_)
            | Self::Indicator(_)
            | Self::Door { .. }
            | Self::IronDoor { .. }
            | Self::IronTrapdoor { .. }
            | Self::CopperBulb { .. }
            | Self::Receiver(_) => Part::Sink,
            Self::Gate(g, _, front) => {
                let (op, delay) = g.op();
                let dir = Dir::ALL[usize::from((front + 2) & 3)];
                Part::Gate { op, dir, delay }
            }
            Self::Observer { front, .. } => {
                let face = mw_signal::facing6_to_face(front)?;
                let back = mw_signal::opposite_face(face)?;
                Part::Port {
                    outs: 1 << back,
                    ins: 0,
                }
            }
        })
    }

    /// 接通后到时自己断开的件。
    pub(crate) fn timed(self) -> bool {
        matches!(self, Self::Switch(..) | Self::Sensor(Sensor::Target))
    }

    /// 手动信号源该送出的强度。
    pub(crate) fn source_level(self) -> Option<u8> {
        match self {
            Self::Switch(_, on) => Some(if on { MAX_LEVEL } else { 0 }),
            Self::SignalBlock => Some(MAX_LEVEL),
            _ => None,
        }
    }
}
