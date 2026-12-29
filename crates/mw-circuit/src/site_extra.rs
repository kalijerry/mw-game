//! 扩展电路元件在 [`Site`] 内的触发与外观状态：铜灯 T 触发器、石/测重压力板、绊线钩/绊线、
//! 陷阱箱与铁门/铁活板门。

use crate::extra_blocks::PlateKind;
use crate::piece::Piece;
use crate::site::{lower_half, Site};
use crate::tripwire::evaluate_tripwires;
use mw_signal::{Cell, Change, MAX_LEVEL};
use std::collections::{BTreeMap, BTreeSet};

/// 扩展电路块的附加运行时状态（零额外方块时保持全空，不影响旧存档与空闲快路）。
#[derive(Clone, Debug, Default)]
pub(crate) struct ExtraState {
    pub(crate) plate_levels: BTreeMap<Cell, u8>,
    pub(crate) hooks: BTreeMap<Cell, u8>,
    pub(crate) hook_on: BTreeSet<Cell>,
    pub(crate) tripwires: BTreeSet<Cell>,
    pub(crate) wire_on: BTreeSet<Cell>,
    pub(crate) trapped_counts: BTreeMap<Cell, u8>,
    pub(crate) bulbs: BTreeSet<Cell>,
    pub(crate) bulb_lit: BTreeSet<Cell>,
    pub(crate) bulb_powered: BTreeSet<Cell>,
    pub(crate) iron_doors: BTreeSet<Cell>,
    pub(crate) iron_retry: BTreeSet<Cell>,
    pub(crate) vibration_sensors: BTreeMap<Cell, Option<u8>>,
    pub(crate) vibration_until: BTreeMap<Cell, u64>,
    pub(crate) vibration_freq: BTreeMap<Cell, u8>,
    pub(crate) crystals: BTreeSet<Cell>,
    pub(crate) last_events: usize,
}

impl ExtraState {
    pub(crate) fn is_quiet(&self) -> bool {
        self.vibration_until.is_empty()
    }
}

impl Site {
    /// 报告本刻石/轻/重压力板上的实体坐标。`living` 为玩家+生物，`drops` 为掉落物等其余实体。
    pub fn update_extra_plates(&mut self, living: &[Cell], drops: &[Cell]) {
        if self.extra_plates.is_empty() {
            return;
        }
        let mut living_counts: BTreeMap<Cell, usize> = BTreeMap::new();
        let mut all_counts: BTreeMap<Cell, usize> = BTreeMap::new();
        for &c in living {
            *living_counts.entry(c).or_insert(0) += 1;
            *all_counts.entry(c).or_insert(0) += 1;
        }
        for &c in drops {
            *all_counts.entry(c).or_insert(0) += 1;
        }
        let plates: Vec<Cell> = self.extra_plates.iter().copied().collect();
        for cell in plates {
            let Some(Piece::ExtraPlate { kind, .. }) = self.shown.get(&cell).map(|s| s.piece)
            else {
                continue;
            };
            let level = match kind {
                PlateKind::Stone => {
                    if living_counts.contains_key(&cell) {
                        MAX_LEVEL
                    } else {
                        0
                    }
                }
                PlateKind::Light => all_counts.get(&cell).copied().unwrap_or(0).min(15) as u8,
                PlateKind::Heavy => {
                    let n = all_counts.get(&cell).copied().unwrap_or(0);
                    n.div_ceil(10).min(15) as u8
                }
            };
            let prev = self.extra.plate_levels.get(&cell).copied().unwrap_or(0);
            if prev != level {
                if level == 0 {
                    self.extra.plate_levels.remove(&cell);
                } else {
                    self.extra.plate_levels.insert(cell, level);
                }
                self.circuit.set_source(cell, level);
                self.enqueue(cell);
            }
        }
    }

    /// 报告本刻实体所在的格子，重新计算配对绊线钩（上限 40 格）与绊线触发状态。
    pub fn update_tripwires(&mut self, entities: &BTreeSet<Cell>) {
        if self.extra.hooks.is_empty() {
            return;
        }
        let hooks: Vec<(Cell, u8)> = self.extra.hooks.iter().map(|(&c, &f)| (c, f)).collect();
        let (new_hooks, new_wires) = evaluate_tripwires(
            &hooks,
            |c| self.extra.tripwires.contains(&c),
            |c| self.extra.hooks.get(&c).copied(),
            entities,
        );
        let old_hooks = std::mem::replace(&mut self.extra.hook_on, new_hooks);
        let moved_hooks: Vec<Cell> = old_hooks
            .symmetric_difference(&self.extra.hook_on)
            .copied()
            .collect();
        for cell in moved_hooks {
            let level = if self.extra.hook_on.contains(&cell) {
                MAX_LEVEL
            } else {
                0
            };
            self.circuit.set_source(cell, level);
            self.enqueue(cell);
        }
        let old_wires = std::mem::replace(&mut self.extra.wire_on, new_wires);
        let moved_wires: Vec<Cell> = old_wires
            .symmetric_difference(&self.extra.wire_on)
            .copied()
            .collect();
        for cell in moved_wires {
            self.enqueue(cell);
        }
    }

    /// 更新某格陷阱箱当前打开的玩家人数（输出 `count.min(15)`）。
    pub fn set_trapped_chest_openers(&mut self, cell: Cell, count: usize) {
        if !matches!(
            self.shown.get(&cell).map(|s| s.piece),
            Some(Piece::TrappedChest)
        ) {
            return;
        }
        let level = count.min(usize::from(MAX_LEVEL)) as u8;
        let prev = self.extra.trapped_counts.get(&cell).copied().unwrap_or(0);
        if prev != level {
            if level == 0 {
                self.extra.trapped_counts.remove(&cell);
            } else {
                self.extra.trapped_counts.insert(cell, level);
            }
            self.circuit.set_source(cell, level);
        }
    }

    /// 铜灯在每个输入上升沿立刻翻转内置 T 触发器（不漏短脉冲）。
    pub(crate) fn step_bulbs(&mut self, changes: &[Change]) {
        if self.extra.bulbs.is_empty() {
            return;
        }
        for c in changes {
            if !self.extra.bulbs.contains(&c.cell) {
                continue;
            }
            if c.old == 0 && c.new > 0 {
                self.extra.bulb_powered.insert(c.cell);
                if !self.extra.bulb_lit.insert(c.cell) {
                    self.extra.bulb_lit.remove(&c.cell);
                }
                self.enqueue(c.cell);
            } else if c.new == 0 {
                self.extra.bulb_powered.remove(&c.cell);
            }
        }
    }

    pub(crate) fn swing_iron_door(
        &mut self,
        lower: Cell,
        writes: &mut BTreeMap<Cell, Piece>,
    ) -> bool {
        let halves = [(lower, false), ([lower[0], lower[1] + 1, lower[2]], true)];
        let open = halves.iter().any(|h| self.circuit.level(h.0) > 0);
        let edge = if open {
            self.extra.iron_doors.insert(lower)
        } else {
            self.extra.iron_doors.remove(&lower)
        };
        let half = |c| self.shown.get(&c).filter(|s| s.loaded).map(|s| s.piece);
        let is_open = |p| match p {
            Some(Piece::IronDoor { open, .. }) => Some(open),
            _ => None,
        };
        let states = halves.map(|h| is_open(half(h.0)));
        let torn = matches!(states, [Some(a), Some(b)] if a != b);
        let moved = self.extra.iron_retry.remove(&lower) || edge || torn;
        if moved {
            for (cell, upper) in halves {
                let now = half(cell);
                if now == Some(Piece::IronDoor { upper, open: !open }) {
                    writes.insert(cell, Piece::IronDoor { upper, open });
                } else {
                    writes.remove(&cell);
                }
            }
        }
        moved
    }

    pub(crate) fn extra_wanted(&self, cell: Cell, piece: Piece) -> Option<Piece> {
        Some(match piece {
            Piece::CopperBulb { tier, .. } => Piece::CopperBulb {
                tier,
                lit: self.extra.bulb_lit.contains(&cell),
            },
            Piece::ExtraPlate { kind, .. } => Piece::ExtraPlate {
                kind,
                on: self.extra.plate_levels.get(&cell).copied().unwrap_or(0) > 0,
            },
            Piece::TripwireHook { front, .. } => Piece::TripwireHook {
                on: self.extra.hook_on.contains(&cell),
                front,
            },
            Piece::Tripwire { .. } => Piece::Tripwire {
                on: self.extra.wire_on.contains(&cell),
            },
            Piece::VibrationSensor { .. } => Piece::VibrationSensor {
                on: self.extra.vibration_until.contains_key(&cell),
            },
            Piece::TunedVibrationSensor { front, .. } => Piece::TunedVibrationSensor {
                on: self.extra.vibration_until.contains_key(&cell),
                front,
            },
            Piece::IronTrapdoor { .. } => Piece::IronTrapdoor {
                open: self.circuit.level(cell) > 0,
            },
            _ => return None,
        })
    }

    pub(crate) fn note_extra_put(&mut self, cell: Cell, old: Option<Piece>, new: Option<Piece>) {
        use crate::piece::Gate;
        if matches!(new, Some(Piece::Gate(Gate::Compare | Gate::Subtract, ..))) {
            self.comparators.insert(cell);
        } else {
            self.comparators.remove(&cell);
        }
        if matches!(new, Some(Piece::ExtraPlate { .. })) {
            self.extra_plates.insert(cell);
        } else {
            self.extra_plates.remove(&cell);
            self.extra.plate_levels.remove(&cell);
        }
        match new {
            Some(Piece::TripwireHook { front, .. }) => {
                self.extra.hooks.insert(cell, front);
            }
            _ => {
                self.extra.hooks.remove(&cell);
                self.extra.hook_on.remove(&cell);
            }
        }
        if matches!(new, Some(Piece::Tripwire { .. })) {
            self.extra.tripwires.insert(cell);
        } else {
            self.extra.tripwires.remove(&cell);
            self.extra.wire_on.remove(&cell);
        }
        if !matches!(new, Some(Piece::TrappedChest)) {
            self.extra.trapped_counts.remove(&cell);
        }
        match new {
            Some(Piece::CopperBulb { lit, .. }) => {
                let fresh = self.extra.bulbs.insert(cell);
                // 仅在刚放下且存档未带点亮状态时按方块外观初始化，避免读档对账或连续脉冲被覆盖。
                if fresh && !self.extra.bulb_lit.contains(&cell) && lit {
                    self.extra.bulb_lit.insert(cell);
                }
            }
            _ => {
                self.extra.bulbs.remove(&cell);
                self.extra.bulb_lit.remove(&cell);
                self.extra.bulb_powered.remove(&cell);
            }
        }
        if let (Some(Piece::IronDoor { upper, .. }), None) = (old, new) {
            self.extra.iron_doors.remove(&lower_half(cell, upper));
            self.extra.iron_retry.remove(&lower_half(cell, upper));
        }
        match new {
            Some(Piece::VibrationSensor { .. }) => {
                self.extra.vibration_sensors.insert(cell, None);
            }
            Some(Piece::TunedVibrationSensor { front, .. }) => {
                self.extra.vibration_sensors.insert(cell, Some(front));
            }
            _ => {
                self.extra.vibration_sensors.remove(&cell);
                self.extra.vibration_until.remove(&cell);
                self.extra.vibration_freq.remove(&cell);
            }
        }
        if matches!(new, Some(Piece::ResonanceCrystal)) {
            self.extra.crystals.insert(cell);
        } else {
            self.extra.crystals.remove(&cell);
        }
    }
}
