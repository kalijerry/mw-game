//! 五大物理中心（CoM / CoL / CoT / CoB / CoD）只读世界坐标快照转换。
//!
//! 严格隔离底层物理类型：对外仅暴露纯标准数组/标量结构，供桌面端与多后端统一绘制 3D 标记。
use super::dash::finite_or_zero;
use crate::game::VoxelGame;
use mw_fleet::{ForceCenter, PhysicalCenters, VehicleTelemetry};
use mw_motion::Pose;
use mw_space_store::SpaceKey;

/// 小于该权重或长度的中心/力向量视为无效并省略显示。
const EPS: f32 = 1e-4;

/// 物理中心种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CenterKind {
    /// 质心（CoM）。
    Com,
    /// 升力/气动中心（CoL）。
    Col,
    /// 推力中心（CoT）。
    Cot,
    /// 浮心（CoB）。
    Cob,
    /// 阻力中心（CoD）。
    Cod,
}

/// 单个物理中心的世界坐标快照与可选受力方向向量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CenterPoint {
    /// 中心类型。
    pub kind: CenterKind,
    /// 世界坐标位置（格）。
    pub world_pos: [f64; 3],
    /// 世界空间归一化受力方向向量；静止态、联机缺矢或非有限时为 `None`。
    pub force_dir: Option<[f32; 3]>,
    /// 合力大小（或质心质量 / 几何权重标量），保证有限且 `>= 0`。
    pub magnitude: f32,
}

/// 一辆载具的五大物理中心世界坐标只读快照。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleCenterMarks {
    /// 载具空间编号。
    pub space: u32,
    /// 是否为当前正在驾驶的载具。
    pub driving: bool,
    /// 五大物理中心，顺序固定为 `[CoM, CoL, CoT, CoB, CoD]`。
    pub centers: [Option<CenterPoint>; 5],
}

fn finite3_f32(v: [f32; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

fn finite3_f64(v: [f64; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

fn pick_force(preferred: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let pref_ok =
        finite3_f32(preferred) && preferred.iter().map(|c| c * c).sum::<f32>() > EPS * EPS;
    if pref_ok {
        preferred
    } else {
        fallback
    }
}

fn convert_center(
    pose: &Pose,
    kind: CenterKind,
    center: ForceCenter,
    force_vec: Option<[f32; 3]>,
    always: bool,
) -> Option<CenterPoint> {
    if !finite3_f32(center.pos) {
        return None;
    }
    let weight = finite_or_zero(center.weight).max(0.0);
    if !always && weight <= EPS {
        return None;
    }
    let local = center.pos.map(f64::from);
    let world_pos = pose.point_out(local);
    if !finite3_f64(world_pos) {
        return None;
    }
    let (force_dir, magnitude) = match force_vec {
        Some(raw) if finite3_f32(raw) => {
            let world_f = pose.way_out(raw.map(f64::from));
            let len_sq = world_f.iter().map(|c| c * c).sum::<f64>();
            if world_f.iter().all(|c| c.is_finite()) && len_sq > f64::from(EPS) * f64::from(EPS) {
                let len = len_sq.sqrt();
                let dir = world_f.map(|c| (c / len) as f32);
                (Some(dir), (len as f32).max(weight))
            } else {
                (None, weight)
            }
        }
        _ => (None, weight),
    };
    Some(CenterPoint {
        kind,
        world_pos,
        force_dir,
        magnitude: finite_or_zero(magnitude).max(0.0),
    })
}

/// 将单辆载具的五大物理中心与局部受力矢量按 `pose` 变换到世界坐标快照。
#[must_use]
pub(super) fn transform_centers(
    pose: &Pose,
    space: u32,
    driving: bool,
    centers: &PhysicalCenters,
    telemetry: &VehicleTelemetry,
) -> VehicleCenterMarks {
    let lift_f = pick_force(telemetry.lift_vec, centers.col.force);
    let thrust_f = pick_force(telemetry.thrust_vec, centers.cot.force);
    let buoy_f = pick_force(telemetry.buoyancy_vec, centers.cob.force);
    let drag_f = pick_force(telemetry.drag_vec, centers.cod.force);
    VehicleCenterMarks {
        space,
        driving,
        centers: [
            convert_center(pose, CenterKind::Com, centers.com, None, true),
            convert_center(pose, CenterKind::Col, centers.col, Some(lift_f), false),
            convert_center(pose, CenterKind::Cot, centers.cot, Some(thrust_f), false),
            convert_center(pose, CenterKind::Cob, centers.cob, Some(buoy_f), false),
            convert_center(pose, CenterKind::Cod, centers.cod, Some(drag_f), false),
        ],
    }
}

impl VoxelGame {
    /// 读取需要绘制 3D 五大物理中心标记的载具列表（驾驶中、准星瞄准或 `max_dist` 内）。
    #[must_use]
    pub fn vehicle_center_marks(&self, max_dist: f64) -> Vec<VehicleCenterMarks> {
        let Some(yard) = self.dim.spaces.yard.as_ref() else {
            return Vec::new();
        };
        let driving = yard.driving;
        let aimed = self.dim.spaces.target_key();
        let eye = self.player().camera().eye.to_array();
        let max_sq = max_dist.max(0.0) * max_dist.max(0.0);
        let mut out = Vec::new();
        for key in yard.fleet.keys() {
            let is_driving = driving == Some(key);
            let is_aimed = aimed == Some(key);
            let Some(pose) = yard.fleet.shown(key) else {
                continue;
            };
            if !is_driving && !is_aimed {
                let d_sq: f64 = (0..3).map(|i| (pose.at[i] - eye[i]).powi(2)).sum();
                if d_sq > max_sq {
                    continue;
                }
            }
            let Some(status) = yard.fleet.status(key) else {
                continue;
            };
            out.push(transform_centers(
                &pose,
                key.0,
                is_driving,
                &status.centers,
                &status.telemetry,
            ));
        }
        out
    }

    /// 供单元测试或调试按指定编号读取单辆载具的世界坐标物理中心快照。
    #[must_use]
    pub fn vehicle_center_marks_for(&self, key: SpaceKey) -> Option<VehicleCenterMarks> {
        let yard = self.dim.spaces.yard.as_ref()?;
        let pose = yard.fleet.shown(key)?;
        let status = yard.fleet.status(key)?;
        Some(transform_centers(
            &pose,
            key.0,
            yard.driving == Some(key),
            &status.centers,
            &status.telemetry,
        ))
    }
}

#[cfg(test)]
mod tests;
