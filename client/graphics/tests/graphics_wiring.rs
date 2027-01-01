//! Pure-CPU integration tests for `mw-graphics` public wiring and invariants.

use glam::DVec3;
use mw_graphics::camera_opt::{
    cpl_reflect_factor, ev100_from_settings, histogram_luma, solve_exposure, CameraExposure,
    ExposureMode, MeterMode, CPL_LOSS_STOPS, TARGET_MID_LUMA,
};
use mw_graphics::caps::{tier_index, Channel, Channels, Item, Level, Reason, Request};
use mw_graphics::lens::{lens_report, LensSettings};
use mw_graphics::origin::{Origin, UNIT};
use mw_graphics::room::tile_bytes;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::{fovy, shader_check, tier_bytes, DrawDetail, DrawTimes};

const TIERS: [Tier; 6] = [
    Tier::Baseline,
    Tier::Low,
    Tier::Medium,
    Tier::High,
    Tier::Top,
    Tier::Cinema,
];

#[test]
fn origin_hysteresis_and_64bit_coord_round_trips() {
    let spawn = Origin::default();
    assert_eq!(spawn.units(), [0, 0]);
    assert_eq!(spawn.blocks(), [0, 0]);
    // Deadband at KEEP = 6144 blocks: exact boundary stays put, beyond shifts.
    assert_eq!(spawn.follow(DVec3::new(6144.0, 64.0, -6144.0)), None);
    let shifted = spawn.follow(DVec3::new(6145.0, 64.0, 0.0)).unwrap();
    assert_eq!(shifted.blocks()[0] % UNIT, 0);
    assert_eq!(shifted.follow(DVec3::new(6144.0, 64.0, 0.0)), None);

    let targets: [i64; 4] = [
        -99_900_000_000,
        -10_000_000_000,
        10_000_000_000,
        99_900_000_000,
    ];
    for target in targets {
        let eye = DVec3::new(target as f64, 70.0, -(target as f64));
        let origin = spawn.follow(eye).unwrap();
        let [ox, oz] = origin.blocks();
        assert_eq!((ox % UNIT, oz % UNIT), (0, 0));
        assert_eq!(origin.shader_units().map(i64::from), origin.units());
        assert_eq!(origin.since(spawn), DVec3::new(ox as f64, 0.0, oz as f64));
        assert_eq!(origin.since_chunks(spawn), [ox / 16, oz / 16]);

        let world = DVec3::new(target as f64 + 0.25, 80.5, -(target as f64) - 0.5);
        let local_d = origin.local_dvec3(world);
        assert_eq!(local_d.y, 80.5);
        assert!(local_d.x.abs() <= (UNIT / 2) as f64 && local_d.z.abs() <= (UNIT / 2) as f64);
        assert!(origin.local(world).is_finite());

        let chunk: [i64; 3] = [target / 16 + 5, 12, -(target / 16) - 3];
        assert_eq!(origin.world_chunk(origin.chunk(chunk)), chunk);
        assert!(origin.try_chunk([i64::MIN, 0, i64::MAX]).is_none());
    }
    let far = spawn
        .follow(DVec3::new(99_900_000_000.0, 0.0, 0.0))
        .unwrap();
    assert!(far.try_chunk([0, 0, 0]).is_none());
}

#[test]
fn fovy_clamps_preserves_order_and_falls_back_on_non_positive() {
    assert!((fovy(30.0, 16.0 / 9.0) - 30.0_f32.to_radians()).abs() < 1e-6);
    assert!((fovy(120.0, 4.0 / 3.0) - 120.0_f32.to_radians()).abs() < 1e-6);
    assert_eq!(fovy(5.0, 1.0), fovy(30.0, 1.0));
    assert_eq!(fovy(180.0, 1.0), fovy(120.0, 1.0));
    assert!(fovy(45.0, 1.5) < fovy(75.0, 1.5));
    assert!(fovy(75.0, 1.5) < fovy(105.0, 1.5));

    let zero_wide = fovy(0.0, 2.0);
    let zero_square = fovy(0.0, 1.0);
    assert_eq!(fovy(-60.0, 2.0), zero_wide);
    assert!(zero_wide <= zero_square);
    assert!(zero_wide.is_finite() && zero_wide > 0.0);
}

#[test]
fn tier_and_tile_bytes_scale_predictably() {
    for tier in TIERS {
        let hd = tier_bytes(tier, [1280, 720]);
        let fhd = tier_bytes(tier, [1920, 1080]);
        let uhd = tier_bytes(tier, [3840, 2160]);
        assert!(hd > 0);
        assert!(hd < fhd);
        assert!(fhd < uhd);
    }

    let size = [1920, 1080];
    assert!(tier_bytes(Tier::Baseline, size) <= tier_bytes(Tier::Medium, size));
    assert!(tier_bytes(Tier::Medium, size) < tier_bytes(Tier::High, size));
    assert!(tier_bytes(Tier::High, size) <= tier_bytes(Tier::Top, size));
    assert!(tier_bytes(Tier::Top, size) <= tier_bytes(Tier::Cinema, size));

    assert_eq!(tile_bytes(0, 16), 0);
    assert_eq!(tile_bytes(16, 0), 0);
    let base = tile_bytes(16, 4);
    assert!(base > 0);
    assert_eq!(tile_bytes(16, 8), base * 2);
    // `tile_bytes` computes `side * side * 4 * 4 / 3 * 3 * layers`, so integer truncation
    // on `/ 3` differs slightly between side=16 and side=32.
    assert!(tile_bytes(32, 4) >= base * 4 && tile_bytes(32, 4) <= base * 4 + 16);
}

#[test]
fn caps_levels_channels_and_requests_obey_algebra() {
    for (idx, level) in Level::ALL.iter().enumerate() {
        assert!(!level.key().is_empty());
        assert_eq!(Level::from_key(level.key()), Some(*level));
        assert_eq!(level.on(), *level != Level::Off);
        if idx > 0 {
            assert!(Level::ALL[idx - 1] < *level);
        }
    }
    assert_eq!(Level::from_key("unknown_level"), None);

    assert_eq!(Channels::NONE.lacks(Channels::ALL), Some(Channel::ALL[0]));
    assert_eq!(Channels::ALL.lacks(Channels::ALL), None);
    let mut set = Channels::NONE;
    for ch in Channel::ALL {
        assert!(!set.has(ch));
        set = set.with(ch);
        assert!(set.has(ch));
        assert_eq!(set.with(ch), set);
    }
    assert_eq!(set, Channels::ALL);
    let minus_depth = set.without(Channel::Depth);
    assert_eq!(minus_depth.lacks(Channels::ALL), Some(Channel::Depth));
    assert_eq!(minus_depth.without(Channel::Depth), minus_depth);

    let indices: Vec<usize> = TIERS.iter().map(|t| tier_index(*t)).collect();
    assert_eq!(indices, vec![0, 1, 2, 3, 4, 5]);

    for tier in TIERS {
        let req = Request::preset(tier);
        for item in Item::ALL {
            assert_eq!(req.own(item), None);
            let preset = req.level(item);
            let overridden = req.with(item, Level::Cinema);
            assert_eq!(overridden.own(item), Some(Level::Cinema));
            assert_eq!(overridden.level(item), Level::Cinema);
            assert_eq!(overridden.without(item).level(item), preset);
        }
    }
}

#[test]
fn lens_report_checks_channels_dependencies_and_precedence() {
    let neutral = LensSettings::default();
    let report = lens_report(&neutral, Channels::ALL, Channels::ALL, |_| true);
    assert!(!report.is_empty());
    let mut keys: Vec<&str> = report.iter().map(|r| r.key).collect();
    keys.sort_unstable();
    let before = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), before, "duplicate lens report keys");
    assert!(report.iter().all(|r| !r.requested && !r.effective));

    let mut s = LensSettings::default();
    s.basic.exposure = 1.0;
    s.basic.glow = 0.5;
    s.basic.focus_distance = Some(8.0);
    let find = |rows: &[mw_graphics::lens::LensReport], k: &str| {
        rows.iter().copied().find(|r| r.key == k).unwrap()
    };

    // Missing device channel takes precedence over missing pack channel.
    let no_both = lens_report(&s, Channels::NONE, Channels::NONE, |_| true);
    assert_eq!(
        find(&no_both, "exposure_compensation").reason,
        Some(Reason::Device(Channel::LinearColor))
    );

    // Pack missing LinearColor reports ToneMapped.
    let no_linear = lens_report(&s, Channels::NONE, Channels::ALL, |_| true);
    assert_eq!(
        find(&no_linear, "exposure_compensation").reason,
        Some(Reason::ToneMapped)
    );
    assert_eq!(
        find(&no_linear, "glow_strength").reason,
        Some(Reason::ToneMapped)
    );

    // All channels present: focus_distance still requires depth_of_field first.
    let full = lens_report(&s, Channels::ALL, Channels::ALL, |_| true);
    assert!(find(&full, "exposure_compensation").effective);
    assert!(find(&full, "glow_strength").effective);
    assert_eq!(
        find(&full, "focus_distance").reason,
        Some(Reason::NeedsFirst("depth_of_field"))
    );
}

#[test]
fn camera_exposure_sanitizes_bounds_and_is_deterministic() {
    let neutral = CameraExposure::default();
    assert!(neutral.is_neutral());
    assert_eq!(neutral.filter_stops(), 0.0);
    assert_eq!(neutral.cpl_uniform(), 0.0);

    let dirty = CameraExposure {
        mode: ExposureMode::Manual,
        aperture: f32::NAN,
        shutter: f32::INFINITY,
        iso: -10.0,
        auto_iso: true,
        auto_iso_max: f32::NEG_INFINITY,
        min_shutter: 999.0,
        meter: MeterMode::Spot,
        histogram: true,
        nd_stops: 250,
        cpl_enabled: true,
        cpl_angle_deg: 360.0,
    };
    let clean = dirty.clamped();
    assert_eq!(clean.aperture, neutral.aperture);
    assert_eq!(clean.shutter, neutral.shutter);
    assert_eq!(clean.iso, 25.0);
    assert_eq!(clean.auto_iso_max, neutral.auto_iso_max);
    assert_eq!(clean.min_shutter, 30.0);
    assert_eq!(clean.nd_stops, 20);
    assert_eq!(clean.cpl_angle_deg, 180.0);
    assert_eq!(clean.filter_stops(), 20.0 + CPL_LOSS_STOPS);
    assert!((clean.cpl_uniform() - 1.0).abs() < 1e-5);
    assert_eq!(
        clean.meter_flags(),
        (MeterMode::Spot.as_u32() + 16 + 32) as f32
    );

    let ev_base = ev100_from_settings(4.0, 1.0 / 125.0, 100.0);
    let ev_half_shutter = ev100_from_settings(4.0, 1.0 / 250.0, 100.0);
    let ev_half_iso = ev100_from_settings(4.0, 1.0 / 125.0, 50.0);
    assert!((ev_half_shutter - (ev_base + 1.0)).abs() < 1e-5);
    assert!((ev_half_iso - (ev_base + 1.0)).abs() < 1e-5);

    assert_eq!(histogram_luma(&[]), TARGET_MID_LUMA);
    assert_eq!(histogram_luma(&[(0.0, 0.0), (1.0, -2.0)]), TARGET_MID_LUMA);
    assert_eq!(cpl_reflect_factor(0.5, false, 90.0), 1.0);
    assert!((cpl_reflect_factor(0.5, true, 0.0) - 1.0).abs() < 1e-5);
    let atten = cpl_reflect_factor(0.6, true, 90.0);
    assert!(atten > 0.0 && atten <= 1.0);

    let a = solve_exposure(clean, 0.5, 0.25);
    let b = solve_exposure(clean, 0.5, 0.25);
    assert_eq!(a, b);
    assert!(a.gain.is_finite() && a.gain > 0.0);
}

#[test]
fn shader_check_validates_good_and_rejects_broken_wgsl() {
    let valid = "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32(i), 0.0, 0.0, 1.0); }\n@fragment fn fs() -> @location(0) vec4<f32> { return vec4<f32>(0.2, 0.4, 0.6, 1.0); }";
    assert!(shader_check::validate(valid).is_ok());

    let bad_syntax = "fn broken( -> f32 { return 1.0; }";
    assert!(!shader_check::validate(bad_syntax).unwrap_err().is_empty());

    let bad_type = "fn mismatch() -> f32 { return vec2<f32>(1.0, 2.0); }";
    assert!(!shader_check::validate(bad_type).unwrap_err().is_empty());
}

#[test]
fn draw_times_defaults_zero_and_excludes_detail_from_total() {
    let zero = DrawTimes::default();
    assert_eq!(zero.total(), 0.0);
    assert_eq!(zero.detail.prepare(), 0.0);

    let times = DrawTimes {
        slot_wait: 1.0,
        turn_wait: 2.0,
        acquire: 3.0,
        scene: 4.0,
        hud: 5.0,
        submit: 6.0,
        present: 7.0,
        detail: DrawDetail {
            cull: 10.0,
            sort: 20.0,
            batch: 30.0,
            write: 40.0,
            hud_mesh: 50.0,
            hud_upload: 60.0,
            hud_record: 70.0,
        },
    };
    assert_eq!(times.total(), 28.0);
    assert_eq!(times.detail.prepare(), 100.0);
}
