//! 地质锤采样、微震三角定位、岩芯柱编录与 `scan_veins` 桥接确定性测试。

use mw_oredist::survey_bridge::{
    core_log_column, hammer_sample, strike_dir_index, triangulate_seismic, SeismicPing,
};
use mw_oredist::world_ore::{scan, scan_veins, DepositInfo};
use mw_oredist::VeinDepositInfo;
use mw_worldgen::vein_grade::GradeTier;
use mw_worldgen::vein_types::VeinArchetype;

fn sample_vein(center: [i64; 3], arch: VeinArchetype, axis: [i64; 3]) -> VeinDepositInfo {
    VeinDepositInfo {
        base: DepositInfo {
            center,
            main: "ore_copper".into(),
            comp: vec![
                ("ore_copper".into(), 240),
                ("ore_iron".into(), 60),
                ("ore_gold".into(), 30),
            ],
            band: "mid".into(),
            remaining: 1200,
            root: center,
        },
        archetype: arch,
        axis,
        depth_range: (16, 48),
        grade_pct: [22, 36, 32, 10],
    }
}

#[test]
fn hammer_sample_returns_grade_strike_and_companion() {
    let v = sample_vein([0, 32, 0], VeinArchetype::FaultLode, [1000, 0, -1000]);
    let s = hammer_sample(&v, 300, false);
    assert_eq!(s.grade, GradeTier::Rich);
    assert_eq!(s.strike_dir, 1);
    assert_eq!(s.strike_word, "NE");
    assert_eq!(s.companion_hint.as_deref(), Some("ore_iron"));
    assert_eq!(strike_dir_index([0, 0, -1000]), 0);
    assert_eq!(strike_dir_index([1000, 0, 0]), 2);
    assert_eq!(strike_dir_index([0, 0, 1000]), 4);
    assert_eq!(strike_dir_index([-1000, 0, 0]), 6);
}

#[test]
fn seismic_triangulation_recovers_hidden_target_deterministically() {
    assert_eq!(triangulate_seismic(&[]), None);
    let target = [30_i64, 24, -18];
    let dist = |p: [i64; 3]| -> u64 {
        let dx = i128::from(p[0] - target[0]);
        let dy = i128::from(p[1] - target[1]);
        let dz = i128::from(p[2] - target[2]);
        (dx * dx + dy * dy + dz * dz).isqrt() as u64
    };
    let pings = [
        SeismicPing {
            origin: [0, 48, 0],
            distance: dist([0, 48, 0]),
        },
        SeismicPing {
            origin: [60, 48, 0],
            distance: dist([60, 48, 0]),
        },
        SeismicPing {
            origin: [30, 48, -48],
            distance: dist([30, 48, -48]),
        },
    ];
    let est = triangulate_seismic(&pings).unwrap();
    let err_x = (est[0] - target[0]).abs();
    let err_y = (est[1] - target[1]).abs();
    let err_z = (est[2] - target[2]).abs();
    assert!(
        err_x <= 2 && err_y <= 2 && err_z <= 2,
        "est={est:?} target={target:?}"
    );
    assert_eq!(triangulate_seismic(&pings), Some(est));
}

#[test]
fn core_log_column_and_scan_veins_preserve_radii() {
    let near = sample_vein([40, 32, 0], VeinArchetype::PorphyryDome, [1000, 0, 0]);
    let mid = sample_vein([90, 24, 0], VeinArchetype::FaultLode, [0, 0, 1000]);
    let far = sample_vein([150, 16, 0], VeinArchetype::MagmaticPipe, [0, 1000, 0]);
    let log = core_log_column(&near, 5);
    assert_eq!(log.len(), 5);
    assert_eq!(log[0].y_top, 48);
    assert_eq!(log[4].y_bot, 16);
    assert!(log.iter().any(|s| s.grade == GradeTier::Rich));

    let veins = [near.clone(), mid.clone(), far.clone()];
    let deps = [near.base, mid.base, far.base];
    assert_eq!(scan(1, [0, 40, 0], &deps).len(), 1);
    assert_eq!(scan(2, [0, 40, 0], &deps).len(), 2);
    assert_eq!(scan(3, [0, 40, 0], &deps).len(), 3);

    let r1 = scan_veins(1, [0, 40, 0], &veins);
    assert_eq!(r1.len(), 1);
    assert_eq!(r1[0].archetype, None);
    let r2 = scan_veins(2, [0, 40, 0], &veins);
    assert_eq!(r2.len(), 2);
    assert_eq!(r2[0].archetype, Some(VeinArchetype::PorphyryDome as u8));
    assert_eq!(r2[1].strike_dir, Some(4));
    assert_eq!(scan_veins(3, [0, 40, 0], &veins).len(), 3);
}
