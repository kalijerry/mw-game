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
mod tests {
    use super::*;
    use mw_motion::Quat;

    #[test]
    fn transforms_all_five_centers_and_force_vectors_with_rotation() {
        // 绕 Y 轴左转 90°：局部 -Z（前）指向世界 -X，局部 +X（右）指向世界 -Z。
        let half = std::f64::consts::FRAC_PI_4;
        let pose = Pose {
            at: [100.0, 70.0, -50.0],
            turn: Quat([0.0, half.sin(), 0.0, half.cos()]),
            velocity: [0.0; 3],
            spin: [0.0; 3],
        };
        let centers = PhysicalCenters {
            com: ForceCenter::mass_center([0.0, 0.0, 0.0], 80.0),
            col: ForceCenter {
                pos: [0.0, 2.0, 1.0],
                force: [0.0, 100.0, 0.0],
                weight: 100.0,
            },
            cot: ForceCenter {
                pos: [0.0, 0.0, -2.0],
                force: [0.0, 0.0, -50.0],
                weight: 50.0,
            },
            cob: ForceCenter {
                pos: [0.0, -1.0, 0.0],
                force: [0.0, 60.0, 0.0],
                weight: 60.0,
            },
            cod: ForceCenter {
                pos: [0.0, 1.0, 0.0],
                force: [0.0, 0.0, 20.0],
                weight: 20.0,
            },
        };
        let tel = VehicleTelemetry::default();
        let snap = transform_centers(&pose, 7, true, &centers, &tel);
        assert_eq!(snap.space, 7);
        assert!(snap.driving);
        // 局部 [0, 2, 1] 绕 +Y 转 90° 后为 [1, 2, 0] + [100, 70, -50] = [101, 72, -50]
        let col = snap.centers[1].unwrap();
        assert!((col.world_pos[0] - 101.0).abs() < 1e-5);
        assert!((col.world_pos[1] - 72.0).abs() < 1e-5);
        assert!((col.world_pos[2] - (-50.0)).abs() < 1e-5);
        let dir = col.force_dir.unwrap();
        assert!((dir[0]).abs() < 1e-5 && (dir[1] - 1.0).abs() < 1e-5 && dir[2].abs() < 1e-5);
        // 推力方向局部 -Z 旋转后指向世界 -X
        let cot = snap.centers[2].unwrap();
        let tdir = cot.force_dir.unwrap();
        assert!((tdir[0] - (-1.0)).abs() < 1e-5 && tdir[1].abs() < 1e-5 && tdir[2].abs() < 1e-5);
        // 阻力方向局部 +Z 旋转后指向世界 +X
        let cod = snap.centers[4].unwrap();
        let ddir = cod.force_dir.unwrap();
        assert!((ddir[0] - 1.0).abs() < 1e-5 && ddir[1].abs() < 1e-5 && ddir[2].abs() < 1e-5);
    }

    #[test]
    fn omits_non_finite_positions_and_zero_optional_centers() {
        let pose = Pose::REST;
        let centers = PhysicalCenters {
            com: ForceCenter::mass_center([f32::NAN, 0.0, 0.0], 10.0),
            col: ForceCenter {
                pos: [0.0, 1.0, 0.0],
                force: [f32::INFINITY, 0.0, 0.0],
                weight: 5.0,
            },
            cot: ForceCenter::default(),
            cob: ForceCenter::default(),
            cod: ForceCenter::default(),
        };
        let tel = VehicleTelemetry::default();
        let snap = transform_centers(&pose, 1, false, &centers, &tel);
        assert!(snap.centers[0].is_none());
        let col = snap.centers[1].unwrap();
        assert!(col.force_dir.is_none());
        assert!((col.magnitude - 5.0).abs() < 1e-5);
        assert!(snap.centers[2].is_none());
        assert!(snap.centers[3].is_none());
        assert!(snap.centers[4].is_none());
    }

    #[test]
    fn prefers_telemetry_force_vectors_over_center_fallback() {
        let pose = Pose::REST;
        let centers = PhysicalCenters {
            com: ForceCenter::mass_center([0.0; 3], 50.0),
            col: ForceCenter {
                pos: [0.0, 1.0, 0.0],
                force: [0.0, 1.0, 0.0],
                weight: 10.0,
            },
            ..Default::default()
        };
        let tel = VehicleTelemetry {
            lift_vec: [0.0, 0.0, -30.0],
            ..Default::default()
        };
        let snap = transform_centers(&pose, 2, true, &centers, &tel);
        let col = snap.centers[1].unwrap();
        assert_eq!(col.force_dir, Some([0.0, 0.0, -1.0]));
        assert!((col.magnitude - 30.0).abs() < 1e-5);
    }
}
