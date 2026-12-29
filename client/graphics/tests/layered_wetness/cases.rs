//! #6007 验收用例：干燥与特效关闭等价、材料分层、连续性、极端角与法线、日夜与室内防漏。

use crate::cloth::{cloth_film_now, cloth_film_prev};
use crate::model::{
    dampness_open_sky, normalize3, soaked_now, soaked_prev, wet_rough_now, wet_rough_prev, Env,
    Skin, CLOTH, FX_BOTH, FX_RAIN, FX_WATER,
};
use crate::turf::{dewy_now, dewy_prev, filmed_now, filmed_prev, lie_of, turf_depth, TURF};

fn skin(albedo: [f32; 3], rough: f32, metal: f32, thin: f32) -> Skin {
    Skin {
        albedo,
        n: [0., 1., 0.],
        rough,
        metal,
        thin,
    }
}

fn day_env(fx: u32, sun_y: f32, sun_share: f32) -> Env {
    let sun_z = (1. - sun_y * sun_y).max(0.).sqrt();
    Env {
        fx,
        sun: [0., sun_y, sun_z],
        sun_share,
    }
}

fn assert_vec3_bits(label: &str, a: [f32; 3], b: [f32; 3]) {
    for i in 0..3 {
        assert_eq!(
            a[i].to_bits(),
            b[i].to_bits(),
            "{label}[{i}]: {a:?} != {b:?}"
        );
    }
}

#[test]
fn dry_and_effects_off_match_previous_baseline_bit_for_bit() {
    let samples = [
        ("stone", skin([0.52, 0.50, 0.48], 0.80, 0.0, 0.0)),
        ("wood", skin([0.42, 0.27, 0.14], 0.72, 0.0, 0.0)),
        ("metal", skin([0.70, 0.72, 0.75], 0.40, 1.0, 0.0)),
        ("mixed", skin([0.55, 0.50, 0.45], 0.80, 0.5, 0.0)),
        ("cloth", skin([0.50, 0.08, 0.06], 0.92, 0.0, 0.0)),
        ("leaf", skin([0.14, 0.36, 0.10], 0.70, 0.0, 0.6)),
    ];
    let v = normalize3([0.32, 0.26, -0.91]);
    for fx in [0, FX_RAIN, FX_WATER, FX_BOTH] {
        let env = day_env(fx, 0.22, 1.);
        for (name, s) in samples {
            let dry = soaked_now(s, 0., 0., fx);
            assert_vec3_bits(&format!("{name}_dry_{fx}"), dry.albedo, s.albedo);
            assert_eq!(dry.rough.to_bits(), s.rough.to_bits());
            assert_eq!(dry.metal.to_bits(), s.metal.to_bits());
            assert_eq!(wet_rough_now(s.rough, 0., fx).to_bits(), s.rough.to_bits());
            if fx != FX_BOTH {
                for step in 0..=10 {
                    let w = step as f32 / 10.;
                    let pool = (w * 2. - 1.).max(0.);
                    let damp = (w * 2.).min(1.).max(pool);
                    let old = soaked_prev(s, damp, pool, fx);
                    let new = soaked_now(s, damp, pool, fx);
                    assert_vec3_bits(&format!("{name}_off_{fx}_{step}"), old.albedo, new.albedo);
                    assert_eq!(old.rough.to_bits(), new.rough.to_bits());
                    assert_eq!(old.metal.to_bits(), new.metal.to_bits());
                    assert_eq!(
                        wet_rough_prev(s.rough, w, fx).to_bits(),
                        wet_rough_now(s.rough, w, fx).to_bits()
                    );
                }
                let (old_c, _) = cloth_film_prev(CLOTH, s, v, 0.15, env);
                let (new_c, _) = cloth_film_now(CLOTH, s, v, 0.15, env);
                assert_vec3_bits(&format!("{name}_cloth_off_{fx}"), old_c, new_c);
                let night = day_env(fx, 0.22, 0.);
                assert_eq!(dewy_prev(v, night).to_bits(), dewy_now(v, night).to_bits());
                assert_eq!(
                    filmed_prev([1.2, 0., 3.4], night).0.to_bits(),
                    filmed_now([1.2, 0., 3.4], night).0.to_bits()
                );
            }
        }
    }
}

#[test]
fn porous_metal_cloth_and_leaves_stay_distinct_across_wetness_stages() {
    let stone = skin([0.52, 0.50, 0.48], 0.80, 0.0, 0.0);
    let stone_damp = soaked_now(stone, 0.5, 0.0, FX_BOTH);
    let stone_film = soaked_now(stone, 1.0, 0.0, FX_BOTH);
    let stone_pool = soaked_now(stone, 1.0, 1.0, FX_BOTH);
    assert!(
        stone_damp.albedo[0] < stone.albedo[0],
        "多孔石面微湿应先吸水变深"
    );
    assert_eq!(
        stone_damp.rough.to_bits(),
        stone.rough.to_bits(),
        "微湿石面不应提前泛亮"
    );
    assert!(
        stone_film.rough > 0.375 && stone_film.rough < stone.rough,
        "薄水膜应保留粗糙纹理"
    );
    assert!((stone_pool.rough - 0.06).abs() < 1e-6, "积水应抹平至 0.06");

    let metal = skin([0.70, 0.72, 0.75], 0.40, 1.0, 0.0);
    let rough_metal = skin([0.60, 0.60, 0.60], 0.80, 1.0, 0.0);
    for m in [metal, rough_metal] {
        for (w, p) in [(0.3, 0.), (0.8, 0.), (1.0, 0.5), (1.0, 1.0)] {
            let out = soaked_now(m, w, p, FX_BOTH);
            assert_vec3_bits("pure_metal_albedo", out.albedo, m.albedo);
            assert!((out.metal - (1. - p)).abs() < 1e-6);
        }
    }

    let mixed = skin([0.52, 0.50, 0.48], 0.80, 0.5, 0.0);
    let mixed_damp = soaked_now(mixed, 0.5, 0.0, FX_BOTH);
    let stone_drop = stone.albedo[0] - stone_damp.albedo[0];
    let mixed_drop = mixed.albedo[0] - mixed_damp.albedo[0];
    assert!(
        (mixed_drop - stone_drop * 0.5).abs() < 1e-6,
        "半金属应只按非金属占比吸水"
    );

    let cloth = skin([0.50, 0.08, 0.06], 0.92, 0.0, 0.0);
    let v = normalize3([0.32, 0.26, -0.91]);
    let env = day_env(FX_BOTH, 0.22, 1.);
    // 微湿阶段（rain_wet = 0.2 -> wet = 0.06）只吸水变暗，不起水膜，并跳过反射估算与外景取样。
    let (micro, micro_cnt) = cloth_film_now(CLOTH, cloth, v, 0.06, env);
    let cloth_micro = soaked_now(cloth, 0.12, 0.0, FX_BOTH);
    assert!(cloth_micro.albedo[0] < cloth.albedo[0]);
    assert_eq!(cloth_micro.rough.to_bits(), cloth.rough.to_bits());
    assert_eq!(micro, [0.; 3]);
    assert_eq!(micro_cnt.gloss, 0);
    assert_eq!(micro_cnt.outside, 0);
    let (mid, _) = cloth_film_now(CLOTH, cloth, v, 0.12, env);
    let (mid_old, _) = cloth_film_prev(CLOTH, cloth, v, 0.12, env);
    assert!(
        mid[0] > 0. && mid[0] < mid_old[0],
        "织物半湿应平缓起膜且低于旧线性值"
    );
    let (full, _) = cloth_film_now(CLOTH, cloth, v, 0.30, env);
    let (full_old, _) = cloth_film_prev(CLOTH, cloth, v, 0.30, env);
    assert_vec3_bits("cloth_full_matches_prev_peak", full, full_old);

    let leaf = skin([0.14, 0.36, 0.10], 0.70, 0.0, 0.6);
    let leaf_old = soaked_prev(leaf, 0.8, 0.0, 0);
    let leaf_now = soaked_now(leaf, 0.8, 0.0, FX_BOTH);
    assert_vec3_bits("leaf_albedo_unchanged", leaf_now.albedo, leaf_old.albedo);
    assert_eq!(leaf_now.rough.to_bits(), leaf_old.rough.to_bits());
}

#[test]
fn wet_rough_matches_soaked_and_transitions_smoothly() {
    for rough in [0.04, 0.2, 0.4, 0.6, 0.8, 1.0] {
        let s = skin([0.5, 0.5, 0.5], rough, 0.0, 0.0);
        let mut prev_r = rough;
        let mut max_step = 0_f32;
        for step in 0..=255 {
            let w = step as f32 / 255.;
            let pool = (w * 2. - 1.).clamp(0., 1.);
            let damp = (w * 2.).min(1.).max(pool);
            let wr = wet_rough_now(rough, w, FX_BOTH);
            let sr = soaked_now(s, damp, pool, FX_BOTH).rough;
            assert!(
                (wr - sr).abs() < 1e-6,
                "rough={rough} w={w}: wet_rough={wr} != soaked={sr}"
            );
            max_step = max_step.max((wr - prev_r).abs());
            prev_r = wr;
        }
        assert!(max_step < 0.02, "rough={rough} 单步跳变过大: {max_step}");
    }
    // 确认旧 wet_rough 在积水处确实停留在 0.375，本次改为与 soaked 一致的 0.06。
    assert!((wet_rough_prev(0.8, 1.0, FX_BOTH) - 0.375).abs() < 1e-6);
    assert!((wet_rough_now(0.8, 1.0, FX_BOTH) - 0.06).abs() < 1e-6);
    assert!((wet_rough_now(0.8, 1.8, FX_BOTH) - 0.06).abs() < 1e-6);
}

#[test]
fn zero_negative_albedo_and_out_of_range_wetness_stay_finite() {
    for albedo in [
        [0., 0., 0.],
        [0.5, 0., 0.],
        [-0.01, 1e-7, 1e-5],
        [1., 1., 1.],
    ] {
        let s = skin(albedo, 0.85, 0.0, 0.0);
        for (w, p) in [(-0.5, -0.2), (0., 0.), (0.5, 0.), (1.5, 1.4)] {
            let out = soaked_now(s, w, p, FX_BOTH);
            for c in out.albedo {
                assert!(c.is_finite(), "albedo={albedo:?} w={w} p={p} -> {out:?}");
            }
            assert!(out.rough.is_finite() && out.rough >= 0. && out.rough <= 1.);
            assert!(out.metal.is_finite() && out.metal >= 0. && out.metal <= 1.);
        }
    }
    let zero_red = soaked_now(skin([0.5, 0., 0.], 0.9, 0., 0.), 0.6, 0., FX_BOTH);
    assert_eq!(zero_red.albedo[1], 0.);
    assert_eq!(zero_red.albedo[2], 0.);
}

#[test]
fn no_double_lighting_on_smooth_cloth() {
    let glossy_cloth = skin([0.5, 0.5, 0.5], 0.25, 0.0, 0.0);
    let v = normalize3([0.32, 0.26, -0.91]);
    let env = day_env(FX_BOTH, 0.22, 1.);
    let (added, counts) = cloth_film_now(CLOTH, glossy_cloth, v, 0.3, env);
    assert_eq!(added, [0.; 3], "基础环境反射已足够时不应重复加光");
    assert_eq!(counts.outside, 0);
}

#[test]
fn extreme_angles_normals_and_day_night_behave_safely() {
    let normals = [
        [0., 1., 0.],
        normalize3([-0.8, 0.6, 0.]),
        normalize3([0.99, 0.14, 0.]),
    ];
    let views = [
        normalize3([0.98, -0.2, 0.]),
        normalize3([1., 0., 0.]),
        normalize3([0.999, 0.02, 0.]),
        normalize3([0.32, 0.26, -0.91]),
        [0., 1., 0.],
    ];
    for n in normals {
        let s = Skin {
            n,
            ..skin([0.5, 0.1, 0.1], 0.92, 0., 0.)
        };
        for v in views {
            for sun_y in [-0.1, 0.05, 0.22, 0.4, 0.5, 0.85, 1.0] {
                for sun_share in [-0.2, 0., 0.5, 1.0, 1.5] {
                    let env = day_env(FX_BOTH, sun_y, sun_share);
                    let (cf, _) = cloth_film_now(CLOTH, s, v, 0.3, env);
                    assert!(cf.iter().all(|c| c.is_finite() && *c >= 0. && *c <= 1.));
                    let d = dewy_now(v, env);
                    assert!(d.is_finite() && (0. ..=2.21).contains(&d));
                    let (f, _) = filmed_now([1.3, 0., 2.7], env);
                    assert!(f.is_finite() && (0. ..=1.61).contains(&f));
                }
            }
        }
    }
    // 夜间低月光：湿草坪不再触发低太阳逆光和暖色反光带，且跳过两次三维噪声。
    let v = normalize3([0., 0.18, -0.983]);
    let night = day_env(FX_BOTH, 0.22, 0.);
    assert!(dewy_prev(v, night) > 1.0);
    assert_eq!(dewy_now(v, night), 0.);
    let (old_f, old_cnt) = filmed_prev([1.3, 0., 2.7], night);
    let (new_f, new_cnt) = filmed_now([1.3, 0., 2.7], night);
    assert!(old_f > 0. && old_cnt.noise == 2);
    assert_eq!(new_f, 0.);
    assert_eq!(new_cnt.noise, 0);

    // 高太阳：跳过两次三维噪声并返回 1。
    let noon = day_env(FX_BOTH, 0.5, 1.);
    assert_eq!(dewy_now(v, noon), 0.);
    let (noon_f, noon_cnt) = filmed_now([1.3, 0., 2.7], noon);
    assert_eq!(noon_f, 1.);
    assert_eq!(noon_cnt.noise, 0);
}

#[test]
fn indoor_no_leak_and_turf_early_outs_are_exact() {
    for sky in [0.0, 0.4, 0.85, 0.93] {
        assert_eq!(dampness_open_sky(1., sky, false), 0.);
        assert_eq!(dampness_open_sky(1., sky, true), 0.);
        assert_eq!(turf_depth(TURF, sky, 1., 1., 1.), (0., false));
    }
    assert_eq!(turf_depth(TURF, 1., 1., 0.08, 1.), (0.076, false));
    let (deep, runs_ripples) = turf_depth(TURF, 1., 1., 0.5, 1.);
    assert!(deep > 0.1 && runs_ripples);

    let slope_grid = |x: i64, y: i64, z: i64| {
        if y == 0 && (x != 1 || z != 0) {
            1
        } else {
            0
        }
    };
    let (old_lie, old_cnt) = lie_of([0.5, 0.5], slope_grid, false);
    let (new_lie, new_cnt) = lie_of([0.5, 0.5], slope_grid, true);
    assert_eq!(old_lie, [0., 0.]);
    assert_eq!(new_lie, [0., 0.]);
    assert!(
        new_cnt.grid < old_cnt.grid,
        "坡边早退应减少查询: {} < {}",
        new_cnt.grid,
        old_cnt.grid
    );
}
