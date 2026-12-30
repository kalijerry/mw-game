//! 擦过缓存、湿地覆盖边界、动态模型反应标记与确定性场景扫描用例。
use super::model::{Config, RayIn};
use super::{assert_same, base_cfg, base_ray, px, solid_buffer};

#[test]
fn grazed_cache_soaked_overwrite_and_mover_reactive_mask_match_baseline() {
    // 细柱产生擦过回退：grazed_pixel 缓存省下第二次 light/shape 读取。
    let thin = solid_buffer(128, 64, |x, _| {
        let z = if x == 64 { 2.8 } else { 80.0 };
        px(
            z,
            [0.8, 0.1, 0.0, 0.0],
            0.1,
            [0.4, 0.5, 0.6],
            [0.2, 0.0, 0.0, 0.0],
            false,
        )
    });
    let ray_graze = RayIn {
        from_z: 1.0,
        dir_z: 1.0,
        screen_u: 0.498,
        screen_du: 0.002,
        rough: 0.2,
        ..base_ray()
    };
    let (old_g, new_g) = assert_same("grazed_cache", &thin, &base_cfg(), &ray_graze);
    assert!(new_g.counts.light <= old_g.counts.light);

    // 湿地 + 深度突变：验证被覆盖与未被覆盖边界都与基线逐位一致。
    let soaked_buf = solid_buffer(128, 64, |x, _| {
        let z = if x % 8 < 2 {
            2.4
        } else if x % 8 < 5 {
            12.0
        } else {
            40.0
        };
        px(
            z,
            [0.8, 0.1, 0.0, 0.0],
            0.1,
            [0.3, 0.6, 0.3],
            [0.3, 0.0, 0.0, 0.8],
            false,
        )
    });
    for (name, rays, soaked, limit) in [
        ("soaked_top", 2, 1.0, None),
        ("soaked_high", 1, 1.0, None),
        ("soaked_limit", 2, 1.0, Some(2.6)),
    ] {
        let cfg = Config {
            soaked_rays: rays,
            soaked_ground: soaked,
            mover_hit_t: limit,
            has_movers: limit.is_some(),
            ..base_cfg()
        };
        assert_same(
            name,
            &soaked_buf,
            &cfg,
            &RayIn {
                rough: 0.35,
                screen_du: 0.005,
                ..base_ray()
            },
        );
    }

    // SEEK_STEPS == 0 且 tracing.steps > 0 时，仍须保留 mover_brushed -> mirror_wary。
    let mover_cfg = Config {
        seek_steps: 0,
        tracing_steps: 64.0,
        has_movers: true,
        mover_brushed: true,
        ..base_cfg()
    };
    let (_, new_mv) = assert_same(
        "zero_seek_mover_wary",
        &thin,
        &mover_cfg,
        &RayIn {
            thin: 0.5,
            ..base_ray()
        },
    );
    assert!(new_mv.mirror_wary > 0.0, "必须保留反应遮罩标记");
    assert_eq!(new_mv.counts.gloss, 1, "薄叶与反应遮罩共用一次光泽度计算");

    // 完整命中且擦过动态模型：仍须更新 mirror_wary 并跳过远景贴图。
    let wall = solid_buffer(64, 64, |_, _| {
        px(
            3.0,
            [0.5, 0.2, 0.0, 0.0],
            0.1,
            [0.7; 3],
            [0.2, 0.0, 0.0, 0.0],
            false,
        )
    });
    let hit_mv = Config {
        has_movers: true,
        mover_brushed: true,
        ..base_cfg()
    };
    let (_, new_hm) = assert_same(
        "full_hit_mover_wary",
        &wall,
        &hit_mv,
        &RayIn {
            screen_du: 0.0,
            ..base_ray()
        },
    );
    assert!(new_hm.mirror_wary > 0.0);
    assert_eq!(new_hm.counts.mirror_map, 0);

    // Medium (SEEK_STEPS == 0, tracing.steps == 0) 跳过薄叶 glossiness 与湿地面散射。
    let med = Config {
        seek_steps: 0,
        tracing_steps: 0.0,
        soaked_ground: 1.0,
        ..base_cfg()
    };
    let (_, new_med) = assert_same(
        "medium_zero_seek",
        &thin,
        &med,
        &RayIn {
            thin: 0.5,
            rough: 0.35,
            ..base_ray()
        },
    );
    assert_eq!(new_med.counts.gloss, 0);
    assert_eq!(new_med.counts.scattered, 0);
}

#[test]
fn deterministic_sweep_matches_baseline_across_scenarios() {
    let scene = solid_buffer(128, 64, |x, y| {
        let z = if x == 63 {
            3.2
        } else if (x / 10 + y / 8) % 3 == 0 {
            9.5
        } else {
            36.0
        };
        let leaf = if (x + y) % 7 == 0 { 0.6 } else { 0.0 };
        let metal = if y > 32 { 1.0 } else { 0.0 };
        let sky = if x < 40 { 0.0 } else { 0.85 };
        let alb = if x % 17 == 0 {
            [0.0; 3]
        } else {
            [0.5, 0.6, 0.7]
        };
        let shape_z = if x % 5 == 0 { 0.5 } else { 0.0 };
        px(
            z,
            [sky, 0.4, if x % 11 == 0 { 0.8 } else { 0.0 }, leaf],
            shape_z,
            alb,
            [0.3, metal, 0.0, 0.0],
            x % 19 == 0,
        )
    });
    let mut seed = 0x1234_5678u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let (mut old_tot, mut new_tot) = (0u64, 0u64);
    for seek_steps in [36, 18, 0] {
        for i in 0..160 {
            let cfg = Config {
                seek_steps,
                soaked_rays: if seek_steps == 36 { 2 } else { 1 },
                soaked_ground: if i % 3 == 0 { 1.0 } else { 0.0 },
                tracing_steps: if seek_steps == 0 && i % 2 == 0 {
                    0.0
                } else {
                    64.0
                },
                planar_z: if i % 7 == 0 { 1.0 } else { 0.0 },
                has_movers: i % 4 == 0,
                mover_hit_t: (i % 8 == 0).then_some(2.0 + next() * 14.0),
                mover_brushed: i % 5 == 0,
                trace_found: if i % 3 == 1 { 1.0 } else { 0.5 },
                trace_open: if i % 3 == 1 { 0.0 } else { 0.5 },
                trace_light: [0.2, 0.3, 0.4],
                ..base_cfg()
            };
            let ray = RayIn {
                rough: [0.06, 0.14, 0.28, 0.45, 0.8][i % 5],
                metal: if i % 2 == 0 { 1.0 } else { 0.0 },
                thin: if i % 4 == 1 { 0.5 } else { 0.0 },
                sky: if i % 3 == 0 { 0.0 } else { 0.9 },
                ao: if i % 9 == 0 { 0.0 } else { 0.8 },
                ray_y: if i % 2 == 0 { 0.3 } else { -0.1 },
                from_z: 1.0 + next() * 10.0,
                dir_z: 0.4 + next() * 1.2,
                screen_u: 0.02 + next() * 0.96,
                screen_du: (next() - 0.5) * 0.03,
            };
            let (old, new) = assert_same("sweep", &scene, &cfg, &ray);
            old_tot += old.counts.total_tex();
            new_tot += new.counts.total_tex();
        }
    }
    assert!(
        new_tot < old_tot,
        "整体取样应下降: old={old_tot} new={new_tot}"
    );
}
