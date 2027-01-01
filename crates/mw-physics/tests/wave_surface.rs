//! 水面解析导数、定时回放、远区域连续性与轨道速度。

use mw_physics::medium::Waves;
use mw_physics::{MediumField, UniformMedium};

#[test]
fn same_position_and_game_time_replay_across_region_origins() {
    let sea = Waves::new(0.8, 20.0).over(UniformMedium::overworld());
    let surface = |x, z, t| sea.sample("sea", [x, 64.0, z], t).water_surface(64.0);
    for t in [0, 8, 16, 25, 5000, 99_999_999, u64::MAX - 1] {
        let here = surface(4.5, -7.25, t);
        assert_eq!(
            here,
            surface(
                4.5 + 1024.0 * 80_000_000.0,
                -7.25 - 1024.0 * 32_000_000.0,
                t
            )
        );
        assert_ne!(here, surface(4.5, -7.25, t + 1));
        assert!((here.height - 64.0).abs() <= 0.8);
        assert!((here.normal.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-12);
        assert_eq!(here, surface(4.5, -7.25, t));
    }
}

#[test]
fn slope_and_vertical_velocity_match_independent_differences() {
    let sea = Waves::new(0.5, 20.0);
    let at = |x, y, z, t| sea.at(t).unwrap().sample([x, y, z], 0.0);
    let w = at(2.0, 0.0, 4.0, 7600);
    // ω²=gk 得三个周期 3950、2949、2196 毫秒，按传播方向分别叠加水平速度分量。
    assert!((w.height - 0.023718019).abs() < 1e-8);
    assert!((w.velocity[0] + 0.279634982).abs() < 1e-8);
    assert!((w.velocity[2] - 0.272295753).abs() < 1e-8);
    let dx = (at(2.001, 0.0, 4.0, 7600).height - at(1.999, 0.0, 4.0, 7600).height) / 0.002;
    let dz = (at(2.0, 0.0, 4.001, 7600).height - at(2.0, 0.0, 3.999, 7600).height) / 0.002;
    let dy = (at(2.0, 0.0, 4.0, 7601).height - at(2.0, 0.0, 4.0, 7599).height) / 0.002;
    assert!((dx + w.normal[0] / w.normal[1]).abs() < 1e-7);
    assert!((dz + w.normal[2] / w.normal[1]).abs() < 1e-7);
    assert!((dy - w.velocity[1]).abs() < 1e-5);
    let deep = at(2.0, -100.0, 4.0, 7600);
    assert_eq!(w.height, deep.height);
    assert!(deep.velocity.iter().all(|v| v.abs() < 1e-5));
}

#[test]
fn invalid_inputs_and_dry_media_do_not_create_waves() {
    for waves in [
        Waves::default(),
        Waves::new(f64::NAN, 20.0),
        Waves::new(0.8, 0.0),
    ] {
        assert!(waves.at(0).is_none());
    }
    let medium = Waves::new(0.8, 20.0).over(UniformMedium::vacuum(0.0));
    let s = medium.sample("void", [0.0; 3], 0).water_surface(5.0);
    assert_eq!(s.height, 5.0);
    assert_eq!(s.normal, [0.0, 1.0, 0.0]);
    assert_eq!(s.velocity, [0.0; 3]);
}
