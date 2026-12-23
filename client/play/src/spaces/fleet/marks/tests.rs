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
