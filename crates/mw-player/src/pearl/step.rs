//! 从 `pearl` 拆出的固定步长弹道与静滞舱悬浮推进。

use super::{
    PearlEvent, PearlState, WarpPearl, PEARL_AIR_DRAG, PEARL_GRAVITY, PEARL_SELF_DAMAGE,
    PEARL_STASIS_BUOYANCY, PEARL_STASIS_CENTER_DRAG, PEARL_WATER_DRAG,
};
use crate::cell::{cell_at, CellVec};
use crate::mobility::BubbleColumn;
use crate::voxel::{Medium, VoxelView};
use glam::{DVec3, Vec3};

/// 单次内部积分步长上限（秒），保证不同帧率/频率下轨迹一致。
const MAX_SUBSTEP_S: f32 = 1.0 / 60.0;
/// 命中实心表面后向来向回退的安全偏移（格），避免脚底嵌进方块。
const IMPACT_BACKOFF: f64 = 0.35;

impl WarpPearl {
    pub(super) fn step_seconds<V: VoxelView + ?Sized>(&mut self, view: &V, dt: f32) -> PearlEvent {
        let mut left = dt;
        let mut out = PearlEvent::None;
        while left > 1e-6 && !self.is_done() {
            let h = left.min(MAX_SUBSTEP_S);
            let ev = self.substep(view, h);
            if !matches!(ev, PearlEvent::None) {
                out = ev;
                if matches!(ev, PearlEvent::Teleport { .. } | PearlEvent::Expired) {
                    return ev;
                }
            }
            left -= h;
        }
        out
    }

    fn substep<V: VoxelView + ?Sized>(&mut self, view: &V, dt: f32) -> PearlEvent {
        match self.state {
            PearlState::Stasis {
                column_cell,
                water_top_y,
                lid_was_open,
            } => self.substep_stasis(view, column_cell, water_top_y, lid_was_open, dt),
            PearlState::Flying => self.substep_flying(view, dt),
            PearlState::Landed { .. } | PearlState::Expired => PearlEvent::None,
        }
    }

    fn substep_stasis<V: VoxelView + ?Sized>(
        &mut self,
        view: &V,
        column_cell: CellVec,
        water_top_y: f64,
        mut lid_was_open: bool,
        dt: f32,
    ) -> PearlEvent {
        let lid_cell = cell_at(DVec3::new(self.pos.x, water_top_y + 0.08, self.pos.z));
        let lid_solid = view.medium(lid_cell) == Medium::Solid;
        let cur_solid = view.medium(cell_at(self.pos)) == Medium::Solid;
        if cur_solid || (lid_was_open && lid_solid) {
            return self.force_trigger();
        }
        if !lid_solid {
            lid_was_open = true;
        }
        let center_x = column_cell.x as f64 + 0.5;
        let center_z = column_cell.z as f64 + 0.5;
        let damp = (-PEARL_STASIS_CENTER_DRAG * dt).exp();
        self.vel.x = self.vel.x * damp + (center_x - self.pos.x) as f32 * 4.0 * dt;
        self.vel.z = self.vel.z * damp + (center_z - self.pos.z) as f32 * 4.0 * dt;
        let target_y = water_top_y - 0.12;
        let dy = (target_y - self.pos.y) as f32;
        self.vel.y = (self.vel.y + (dy * PEARL_STASIS_BUOYANCY - PEARL_GRAVITY * 0.1) * dt)
            * (-3.0 * dt).exp();
        self.pos += self.vel.as_dvec3() * f64::from(dt);
        self.state = PearlState::Stasis {
            column_cell,
            water_top_y,
            lid_was_open,
        };
        PearlEvent::None
    }

    fn substep_flying<V: VoxelView + ?Sized>(&mut self, view: &V, dt: f32) -> PearlEvent {
        let cur = cell_at(self.pos);
        let drag = if view.medium(cur) == Medium::Liquid {
            PEARL_WATER_DRAG
        } else {
            PEARL_AIR_DRAG
        };
        let keep = (-drag * dt).exp();
        self.vel.x *= keep;
        self.vel.z *= keep;
        self.vel.y = (self.vel.y - PEARL_GRAVITY * dt) * keep;
        let delta = self.vel.as_dvec3() * f64::from(dt);
        let dist = delta.length();
        let samples = (dist / 0.25).ceil().max(1.0) as u32;
        let start = self.pos;
        for step in 1..=samples {
            let t = f64::from(step) / f64::from(samples);
            let probe = start + delta * t;
            let cell = cell_at(probe);
            if view.medium(cell) == Medium::Solid {
                let back = if dist > 1e-6 {
                    -delta / dist * IMPACT_BACKOFF
                } else {
                    DVec3::ZERO
                };
                let feet = probe + back;
                self.pos = feet;
                self.vel = Vec3::ZERO;
                self.state = PearlState::Landed { feet, cell };
                return PearlEvent::Teleport {
                    owner: self.owner,
                    feet,
                    cell,
                    damage: PEARL_SELF_DAMAGE,
                };
            }
            if let Some((col, top_y)) = bubble_up_surface(view, cell) {
                let lid = cell_at(DVec3::new(probe.x, top_y + 0.08, probe.z));
                self.pos = DVec3::new(
                    col.x as f64 + 0.5,
                    probe.y.min(top_y - 0.05),
                    col.z as f64 + 0.5,
                );
                self.vel *= 0.2;
                self.state = PearlState::Stasis {
                    column_cell: col,
                    water_top_y: top_y,
                    lid_was_open: view.medium(lid) != Medium::Solid,
                };
                return PearlEvent::EnteredStasis { cell: col };
            }
        }
        self.pos = start + delta;
        PearlEvent::None
    }
}

/// 若 `cell` 为上升气泡柱液体格（或其正下方为上升气泡柱液体），返回 `(气泡柱格, 顶面高度)`。
fn bubble_up_surface<V: VoxelView + ?Sized>(view: &V, cell: CellVec) -> Option<(CellVec, f64)> {
    if view.medium(cell) != Medium::Liquid {
        return None;
    }
    let is_up = view.bubble_column(cell) == BubbleColumn::Up
        || view.bubble_column(cell - CellVec::Y) == BubbleColumn::Up;
    if !is_up {
        return None;
    }
    let mut top = cell;
    for _ in 0..32 {
        let above = top + CellVec::Y;
        if view.medium(above) != Medium::Liquid {
            break;
        }
        top = above;
    }
    let top_y = top.y as f64 + f64::from(view.fluid_height(top));
    Some((top, top_y))
}
