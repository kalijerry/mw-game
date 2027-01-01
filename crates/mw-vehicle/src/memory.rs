//! 载具需要随存档、冻结/解冻和跨区域迁移一并保留的运行记忆。
use crate::armor_bridge::apply_armor_breaches;
use crate::cell::Cell3;
use crate::craft::Craft;
use crate::dense::Dense;
use crate::drive::Controls;
use crate::flood::{build_holds, Hold};
use crate::hydro_geom::build_hydro_cells;
use crate::seal::rooms_in;
use crate::wheel::Wheel;
use crate::{BallastControl, BallastStatus};
use rapier3d::prelude::Vector;
use std::collections::BTreeSet;
mod hydraulic;

/// 已破损但仍需追踪进水与壳壁排水的船舱记录。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BreachedHold {
    /// 破损舱内部空格（载具局部格坐标）。
    pub cells: Vec<Cell3>,
    /// 进水比例（`0.0..=1.0`）。
    pub flood: f32,
}

/// 格子和姿态之外还要存的东西。读档时交给 [`crate::World::recall`]，否则热量、船水和破损舱会凭空消失。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    /// 压载与活动舱口状态，供存档、冻结和区域间移交。旧档缺少此字段时按空舱、闭阀处理。
    pub hydraulics: Option<Box<HydraulicMemory>>,
    /// 操作杆的位置。
    pub controls: Controls,
    /// 车轮的转向和悬挂。
    pub wheels: Vec<Wheel>,
    /// 各舱室进了多少水，次序由格子决定。
    pub flood: Vec<f32>,
    /// 气室温度，`0.0..=1.0`。
    pub heat: f32,
    /// 已破损但仍需保留进水与壳壁排水的舱室列表。
    pub breached: Vec<BreachedHold>,
}

/// 载具的泵控制、压载水、上一拍排水量与开启的舱口。恢复时重新按格子识别舱室。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HydraulicMemory {
    control: BallastControl,
    available: f32,
    status: BallastStatus,
    displacement: f32,
    open: Vec<Cell3>,
}

impl crate::drive::ballast::Ballast {
    /// 在主块更新格子缓存前，按存活格分配各断块的压载水与舱口。新装的格子不带水。
    /// 无压载水且无开启舱口的普通载具无需遍历或分配。
    pub(crate) fn split_water(&self, parts: &[crate::Grid]) -> Vec<Option<Box<HydraulicMemory>>> {
        if self.status.volume == 0.0 && self.hatches.is_empty() {
            return Vec::new();
        }
        let opened: BTreeSet<_> = self.hatches.iter().map(|h| h.cell).collect();
        parts
            .iter()
            .map(|part| {
                let mut open = Vec::new();
                let (mut kept, mut capacity) = (0_usize, 0_usize);
                for (cell, value) in part.iter() {
                    match value.part {
                        crate::Part::Ballast => {
                            capacity += 1;
                            kept += usize::from(self.tanks.binary_search(&cell).is_ok());
                        }
                        crate::Part::Hatch if opened.contains(&cell) => open.push(cell),
                        _ => {}
                    }
                }
                if open.is_empty() && (kept == 0 || self.status.volume == 0.0) {
                    return None;
                }
                let ratio = kept as f32 / self.status.capacity.max(1.0);
                // 断块没有原船的外部电源与驾驶指令，泵默认停机。
                Some(Box::new(HydraulicMemory {
                    open,
                    status: BallastStatus {
                        capacity: capacity as f32,
                        volume: (self.status.volume * ratio).min(capacity as f32),
                        mass: self.status.mass * ratio,
                        ..BallastStatus::default()
                    },
                    ..HydraulicMemory::default()
                }))
            })
            .collect()
    }
}

pub(crate) fn clamp_unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl Craft {
    pub fn memory(&self) -> Memory {
        let breached = self
            .holds
            .iter()
            .filter(|h| !h.gas && h.breached && !h.raw_cells.is_empty())
            .map(|h| BreachedHold {
                cells: h.raw_cells.clone(),
                flood: clamp_unit(h.flood),
            })
            .collect();
        Memory {
            hydraulics: (!self.ballast.tanks.is_empty() || !self.ballast.hatches.is_empty()).then(
                || {
                    // 运行时按舱室聚集，保存时只按局部格排序，避免依赖临时舱号。
                    let mut open: Vec<_> = self.ballast.hatches.iter().map(|h| h.cell).collect();
                    open.sort_unstable();
                    Box::new(HydraulicMemory {
                        control: self.ballast.control,
                        available: self.ballast.available,
                        status: self.ballast.status,
                        displacement: if self.ballast.tanks.is_empty() {
                            0.0
                        } else {
                            self.hydro_status.displacement
                        },
                        open,
                    })
                },
            ),
            controls: self.controls,
            wheels: self.wheels.clone(),
            flood: self.holds.iter().map(|h| h.flood).collect(),
            heat: clamp_unit(self.heat),
            breached,
        }
    }

    pub fn recall(&mut self, m: &Memory) {
        self.controls = m.controls.clean();
        self.heat = clamp_unit(m.heat);
        for w in &mut self.wheels {
            if let Some(o) = m.wheels.iter().find(|o| o.cell == w.cell) {
                *w = *o;
            }
        }
        if !m.breached.is_empty() || self.holds.iter().any(|h| h.breached) {
            if let Some(dense) = Dense::new(&self.grid) {
                let rooms = rooms_in(&dense);
                let mut old: Vec<Hold> =
                    self.holds.iter().filter(|h| !h.breached).cloned().collect();
                for b in &m.breached {
                    let mut raw = b.cells.clone();
                    raw.sort_unstable();
                    raw.dedup();
                    if raw.is_empty() {
                        continue;
                    }
                    old.push(Hold {
                        openings: Vec::new(),
                        raw_cells: raw,
                        cells: Vec::new(),
                        gas: false,
                        breached: true,
                        flood: clamp_unit(b.flood),
                        flood_center: Vector::ZERO,
                        free_surface_i: (0.0, 0.0),
                    });
                }
                self.holds = build_holds(rooms, &dense, old, None);
                if let Some(a) = &self.armor {
                    apply_armor_breaches(&mut self.holds, &a.topology, &a.state);
                }
                self.hydro_cells = build_hydro_cells(&self.grid, &self.holds);
            }
        }
        for (h, &f) in self.holds.iter_mut().zip(&m.flood) {
            h.flood = clamp_unit(f);
        }
        let empty = HydraulicMemory::default();
        let memory = m.hydraulics.as_deref().unwrap_or(&empty);
        let b = &mut self.ballast;
        b.hatches = memory
            .open
            .iter()
            .filter_map(|&cell| crate::seal::Hatch::locate(&self.grid, &self.holds, cell))
            .collect();
        b.hatches.sort_unstable_by_key(|h| (h.hold, h.cell));
        b.hold_count = self.holds.len();
        if !b.tanks.is_empty() || m.hydraulics.is_some() {
            let saved = if memory.status.capacity == b.status.capacity {
                memory
            } else {
                &empty
            };
            b.control = saved.control;
            b.available = saved.available;
            b.status = BallastStatus {
                capacity: b.status.capacity,
                ..saved.status
            };
            self.hydro_status.displacement = saved.displacement;
        }
        self.sync_flood_cache();
    }
}
