//! 介质场、大气密度廓线、真空截断与气体浮力密度差验收测试（#3207）。
use mw_physics::{
    gas_buoyancy_delta, AtmosphereProfile, DimensionId, MediumField, MediumTable, UniformMedium,
    DEFAULT_BASE_Y, DEFAULT_CUTOFF_ALT, DEFAULT_SCALE_HEIGHT, DEFAULT_SEA_AIR_DENSITY,
    DEFAULT_TAPER_START, DEFAULT_WATER_DENSITY,
};

#[test]
fn exponential_decay_matches_formula_and_taper_is_monotonic_continuous() {
    let profile = AtmosphereProfile::overworld();
    profile.validate().expect("default profile must be valid");
    assert_eq!(profile.rho_0, DEFAULT_SEA_AIR_DENSITY);
    assert_eq!(profile.base_y, DEFAULT_BASE_Y);
    assert_eq!(profile.scale_height, DEFAULT_SCALE_HEIGHT);
    assert_eq!(profile.taper_start, DEFAULT_TAPER_START);
    assert_eq!(profile.cutoff_alt, DEFAULT_CUTOFF_ALT);
    assert_eq!(profile.water_density, DEFAULT_WATER_DENSITY);

    // 海平面及以下恒为 rho_0，相对静压为 1.0。
    for y in [-100.0, 0.0, DEFAULT_BASE_Y] {
        let s = profile.sample("base:overworld", [0.0, y, 0.0], 0);
        assert_eq!(s.air_density, profile.rho_0);
        assert_eq!(s.ambient_pressure, 1.0);
        assert_eq!(s.water_density, profile.water_density);
        assert_eq!(s.temperature_k, profile.sea_temp_k);
    }

    // 指数衰减段误差 < 1e-12。
    for y in [100.0, 128.0, 256.0, 384.0, 512.0, 800.0, 1199.0] {
        let expected = profile.rho_0 * (-(y - profile.base_y) / profile.scale_height).exp();
        let actual = profile.air_density_at(y);
        assert!(
            (actual - expected).abs() < 1e-12,
            "y={y}: actual={actual}, expected={expected}"
        );
    }

    // ADR-0013 过渡中点核对：y=1400 时平滑系数为 0.5。
    let mid_expected = profile.rho_0 * (-(1400.0_f64 - 64.0) / 400.0).exp() * 0.5;
    assert!((profile.air_density_at(1400.0) - mid_expected).abs() < 1e-12);

    // 过渡区单调递减且连续，无阶跃跳变。
    let mut prev = profile.air_density_at(DEFAULT_TAPER_START);
    let steps = 400;
    let span = DEFAULT_CUTOFF_ALT - DEFAULT_TAPER_START;
    for i in 1..=steps {
        let y = DEFAULT_TAPER_START + span * (f64::from(i) / f64::from(steps));
        let cur = profile.air_density_at(y);
        assert!(
            cur <= prev,
            "non-monotonic at y={y}: cur={cur} > prev={prev}"
        );
        assert!((prev - cur) < 1e-4, "jump at y={y}: delta={}", prev - cur);
        prev = cur;
    }
    assert_eq!(prev, 0.0);

    // 截断高度及以上严格为零。
    for y in [DEFAULT_CUTOFF_ALT, 2000.0, 100_000.0] {
        let s = profile.sample("base:overworld", [1.0, y, -2.0], 50);
        assert_eq!(s.air_density, 0.0);
        assert_eq!(s.ambient_pressure, 0.0);
    }
}

#[test]
fn issue_3207_reference_altitude_samples() {
    let profile = AtmosphereProfile {
        rho_0: 0.026,
        base_y: 0.0,
        scale_height: 400.0,
        taper_start: 1200.0,
        cutoff_alt: 1600.0,
        ..AtmosphereProfile::overworld()
    };
    profile.validate().expect("reference profile valid");

    let cases = [
        (100.0, 0.02025),
        (200.0, 0.01577),
        (400.0, 0.00956),
        (800.0, 0.00352),
    ];
    for (y, approx) in cases {
        let actual = profile.air_density_at(y);
        let exact = 0.026 * (-y / 400.0).exp();
        assert!((actual - exact).abs() < 1e-12);
        assert!(
            (actual - approx).abs() < 1e-5,
            "y={y}: actual={actual}, approx={approx}"
        );
    }
}

#[test]
fn vacuum_profile_and_uniform_medium_behave_correctly() {
    let vac = AtmosphereProfile::vacuum(1.25);
    vac.validate().expect("vacuum profile must be valid");
    for y in [-1000.0, 0.0, 64.0, 5000.0] {
        let s = vac.sample("base:orbit", [10.0, y, -20.0], 100);
        assert_eq!(s.air_density, 0.0);
        assert_eq!(s.ambient_pressure, 0.0);
        assert_eq!(s.water_density, 1.25);
        assert_eq!(gas_buoyancy_delta(s.air_density, 288.0, 400.0), 0.0);
    }

    let uniform = UniformMedium::new(0.02, 1.0, 0.8, 300.0).expect("valid uniform");
    let s = uniform.sample("any", [1.0, 9999.0, 3.0], 42);
    assert_eq!(s.air_density, 0.02);
    assert_eq!(s.water_density, 1.0);
    assert_eq!(s.ambient_pressure, 0.8);
    assert_eq!(s.temperature_k, 300.0);
    assert_eq!(s.time_ms, 42);
    assert_eq!(s.position, [1.0, 9999.0, 3.0]);

    let vac_u = UniformMedium::vacuum(0.5);
    let sv = vac_u.sample("base:orbit", [0.0; 3], 0);
    assert_eq!(sv.air_density, 0.0);
    assert_eq!(sv.ambient_pressure, 0.0);
    assert_eq!(sv.water_density, 0.5);

    assert!(UniformMedium::new(-0.1, 1.0, 1.0, 288.0).is_err());
    assert!(UniformMedium::new(0.026, f64::NAN, 1.0, 288.0).is_err());
}

#[test]
fn medium_table_dispatches_by_dimension_and_falls_back() {
    let mut table = MediumTable::default();
    let orbit_id = DimensionId::new("base:orbit").expect("valid dim id");
    table.set_dimension(orbit_id, AtmosphereProfile::vacuum(0.0));

    let orbit = table.sample("base:orbit", [0.0, 64.0, 0.0], 10);
    assert_eq!(orbit.air_density, 0.0);
    assert_eq!(orbit.ambient_pressure, 0.0);
    assert_eq!(orbit.water_density, 0.0);

    let fallback = table.sample("base:unknown_planet", [0.0, 64.0, 0.0], 10);
    assert_eq!(fallback.air_density, DEFAULT_SEA_AIR_DENSITY);
    assert_eq!(fallback.ambient_pressure, 1.0);
}

#[test]
fn determinism_and_non_finite_safety() {
    let profile = AtmosphereProfile::overworld();
    let a = profile.sample("base:overworld", [3.25, 312.5, -9.75], 12345);
    let b = profile.sample("base:overworld", [3.25, 312.5, -9.75], 12345);
    assert_eq!(a.air_density.to_bits(), b.air_density.to_bits());
    assert_eq!(a.water_density.to_bits(), b.water_density.to_bits());
    assert_eq!(a.ambient_pressure.to_bits(), b.ambient_pressure.to_bits());
    assert_eq!(a.temperature_k.to_bits(), b.temperature_k.to_bits());

    // 非有限坐标不 panic 且物理标量均有限非负。
    for bad_y in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let s = profile.sample("base:overworld", [0.0, bad_y, 0.0], 0);
        assert!(s.air_density.is_finite() && s.air_density >= 0.0);
        assert!(s.ambient_pressure.is_finite() && s.ambient_pressure >= 0.0);
        assert!(s.water_density.is_finite() && s.water_density >= 0.0);
        assert!(s.temperature_k.is_finite() && s.temperature_k >= 0.0);
    }

    // 负温度与非有限廓线字段安全钳制不 panic。
    let messy = AtmosphereProfile {
        rho_0: f64::NAN,
        water_density: -2.0,
        sea_temp_k: -10.0,
        min_temp_k: -50.0,
        ..AtmosphereProfile::overworld()
    };
    assert!(messy.validate().is_err());
    let sm = messy.sample("x", [0.0, 100.0, 0.0], 0);
    assert_eq!(sm.air_density, 0.0);
    assert_eq!(sm.water_density, 0.0);
    assert_eq!(sm.ambient_pressure, 0.0);
    assert_eq!(sm.temperature_k, 0.0);

    // 极高海拔温度钳制到 min_temp_k。
    assert_eq!(profile.temperature_at(1_000_000.0), profile.min_temp_k);
}

#[test]
fn gas_buoyancy_delta_formula_and_guards() {
    let delta = gas_buoyancy_delta(0.026, 288.0, 384.0);
    assert!((delta - 0.0065).abs() < 1e-12, "delta={delta}");

    // 气体不比环境热时无浮力密度差。
    assert_eq!(gas_buoyancy_delta(0.026, 288.0, 288.0), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, 288.0, 200.0), 0.0);

    // 真空、零/负温度与非有限输入均返回 0.0。
    assert_eq!(gas_buoyancy_delta(0.0, 288.0, 384.0), 0.0);
    assert_eq!(gas_buoyancy_delta(-0.026, 288.0, 384.0), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, 0.0, 384.0), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, -10.0, 384.0), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, 288.0, 0.0), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, 288.0, -300.0), 0.0);
    assert_eq!(gas_buoyancy_delta(f64::NAN, 288.0, 384.0), 0.0);
    assert_eq!(gas_buoyancy_delta(f64::INFINITY, 288.0, 384.0), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, f64::NAN, 384.0), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, 288.0, f64::INFINITY), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, 288.0, f64::NAN), 0.0);
    assert_eq!(gas_buoyancy_delta(0.026, 1e-300, 1e-308), 0.0);
}

#[test]
fn validate_rejects_invalid_bounds() {
    let bad_scale = AtmosphereProfile {
        scale_height: 0.0,
        ..AtmosphereProfile::overworld()
    };
    assert!(bad_scale.validate().is_err());

    let bad_order = AtmosphereProfile {
        taper_start: 1800.0,
        cutoff_alt: 1600.0,
        ..AtmosphereProfile::overworld()
    };
    assert!(bad_order.validate().is_err());

    let bad_temp = AtmosphereProfile {
        sea_temp_k: 200.0,
        min_temp_k: 250.0,
        ..AtmosphereProfile::overworld()
    };
    assert!(bad_temp.validate().is_err());
}
