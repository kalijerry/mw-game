//! 载具装甲气动劣化与炮塔座圈邻格阻尼/卡滞纯查询。
use crate::armor::CraftArmor;
use crate::armor_collider::clearance_offset;
use crate::cell::Cell3;

/// 单个翼面/舵面单元因装甲损伤产生的气动折减系数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AeroCellDegrade {
    /// 升力缩放系数（完好时为 `1.0`）。
    pub lift_scale: f32,
    /// 最大升力系数 `C_Lmax` 折减倍率（低于 `1.0` 表示提前失速）。
    pub cl_max_scale: f32,
    /// 附加寄生/分离阻力系数（完好时为 `0.0`）。
    pub drag_add: f32,
}

impl AeroCellDegrade {
    /// 完好无损的气动基准系数。
    pub const INTACT: Self = Self {
        lift_scale: 1.0,
        cl_max_scale: 1.0,
        drag_add: 0.0,
    };
}

/// 炮塔座圈邻格塑性凹陷导致的摩擦阻尼与卡滞查询结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurretRingDrag {
    /// 邻格最大绝对凹陷比例（相对单格尺寸）。
    pub max_neighbor_dent: f32,
    /// 附加旋转阻尼倍率（完好时为 `1.0`）。
    pub damping_multiplier: f32,
    /// 附加旋转阻力矩（完好时为 `0.0`）。
    pub extra_drag: f32,
    /// 是否因严重凹陷侵入座圈净空而发生卡滞锁定。
    pub jammed: bool,
}

impl CraftArmor {
    /// 查询单个翼面/舵面格因屈曲、残余凹陷与断缝产生的升阻力折减。
    pub(crate) fn aero_degrade(&self, cell: Cell3) -> AeroCellDegrade {
        if !self.state.is_active() {
            return AeroCellDegrade::INTACT;
        }
        let Some(strip_id) = self.topology.strip_at(cell) else {
            return AeroCellDegrade::INTACT;
        };
        let mut lift_scale = 1.0_f32;
        let mut cl_max_scale = 1.0_f32;
        let mut drag_add = 0.0_f32;

        if self.state.is_strip_buckled(strip_id) {
            lift_scale *= 0.65;
            cl_max_scale *= 0.72;
            drag_add += 0.12;
        }
        let dent_ratio = clearance_offset(cell, &self.state, &self.tuning).abs();
        if dent_ratio > 1e-4 {
            lift_scale *= (1.0 - 0.25 * dent_ratio).clamp(0.45, 1.0);
            cl_max_scale *= (1.0 - 0.35 * dent_ratio).clamp(0.40, 1.0);
            drag_add += 0.25 * dent_ratio;
        }
        let severed_touch = self
            .topology
            .seams_touching_cell(cell)
            .iter()
            .filter(|&&sid| self.state.is_seam_severed(sid))
            .count();
        if severed_touch > 0 {
            let s = severed_touch.min(4) as i32;
            lift_scale *= 0.70_f32.powi(s);
            cl_max_scale *= 0.80_f32.powi(s);
            drag_add += 0.18 * s as f32;
        }
        AeroCellDegrade {
            lift_scale: lift_scale.clamp(0.10, 1.0),
            cl_max_scale: cl_max_scale.clamp(0.30, 1.0),
            drag_add,
        }
    }

    /// 查询炮塔座圈格周边邻格凹陷导致的附加摩擦阻尼与卡滞状态。
    pub(crate) fn turret_ring_drag(&self, ring_cell: Cell3, radius: i32) -> TurretRingDrag {
        let r = radius.clamp(1, 3);
        let mut max_d = 0.0_f32;
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let nb = [ring_cell[0] + dx, ring_cell[1] + dy, ring_cell[2] + dz];
                    max_d = max_d.max(clearance_offset(nb, &self.state, &self.tuning).abs());
                }
            }
        }
        let thr = self.tuning.dent_collision_threshold_ratio.max(0.01);
        let start = 0.5 * thr;
        let jam_at = (1.8 * thr).min(self.tuning.max_plastic_dent_ratio);
        if max_d < start {
            return TurretRingDrag {
                max_neighbor_dent: max_d,
                damping_multiplier: 1.0,
                extra_drag: 0.0,
                jammed: false,
            };
        }
        let t = ((max_d - start) / (jam_at - start).max(1e-4)).clamp(0.0, 1.0);
        TurretRingDrag {
            max_neighbor_dent: max_d,
            damping_multiplier: 1.0 + 5.0 * t * t,
            extra_drag: 2.0 * t + 8.0 * t * t,
            jammed: max_d >= jam_at,
        }
    }
}
