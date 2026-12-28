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
use rapier3d::prelude::Vector;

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
                self.holds = build_holds(rooms, &self.grid, &dense, old, None);
                if let Some(a) = &self.armor {
                    apply_armor_breaches(&mut self.holds, &a.topology, &a.state);
                }
                self.hydro_cells = build_hydro_cells(&self.grid, &self.holds);
            }
        }
        for (h, &f) in self.holds.iter_mut().zip(&m.flood) {
            h.flood = clamp_unit(f);
        }
        self.sync_flood_cache();
    }
}
