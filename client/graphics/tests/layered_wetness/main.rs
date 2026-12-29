//! #6007 分层水膜、材料湿润与日夜草地反光的离线确定性验证（不依赖 GPU）。
mod cases;
mod cloth;
mod model;
mod turf;

use mw_graphics::voxel::pack::{ShaderPack, Tier};
use wgpu::naga::front::wgsl;
use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

#[test]
fn all_builtin_tiers_validate_in_both_blend_modes() {
    for tier in [
        Tier::Baseline,
        Tier::Low,
        Tier::Medium,
        Tier::High,
        Tier::Top,
    ] {
        let pack = ShaderPack::builtin_for(tier);
        for dual in [true, false] {
            let source = pack.compiled(dual);
            let module = wgsl::parse_str(&source).unwrap_or_else(|e| {
                panic!(
                    "{} (dual={dual}):\n{}",
                    pack.origin,
                    e.emit_to_string(&source)
                )
            });
            Validator::new(ValidationFlags::all(), Capabilities::all())
                .validate(&module)
                .unwrap_or_else(|e| {
                    panic!(
                        "{} (dual={dual}):\n{}",
                        pack.origin,
                        e.emit_to_string(&source)
                    )
                });
        }
    }
}

#[test]
fn shader_guards_match_layered_wetness_model() {
    let puddles = include_str!("../../src/voxel/shaders/top/puddles.wgsl");
    for needle in [
        "fn layered_rain() -> bool { return on(FX_RAIN) && on(FX_WATER); }",
        "let wet = clamp(g.far.w, 0., 1.) * smoothstep(0.93, 0.99, sky);",
        "if d2 <= 1.3 * 1.3 { return vec2(0.); }",
        "if o.depth > 0.1 {",
        "let film = smoothstep(0.2, 0.85, damp);",
        "if film <= 0. { return vec3(0.); }",
        "clamp(day.haze.w, 0., 1.)",
        "let extra = water * facing - glossiness(s, v).x;",
        "return select(film, mix(film, 0.06, pool), layered);",
    ] {
        assert!(puddles.contains(needle), "puddles.wgsl 缺少 {needle}");
    }

    let material = include_str!("../../src/voxel/shaders/top/material.wgsl");
    for needle in [
        "let p = clamp(pool, 0., 1.);",
        "let damp = clamp(max(wet, p), 0., 1.);",
        "let deep = select(pow(max(s.albedo, vec3(1e-6)), vec3(1.35)), vec3(0.), s.albedo <= vec3(0.));",
        "o.rough = film_rough(s.rough, limit, damp, p, layered);",
        "o.rough = mix(o.rough, 0.06, p);",
    ] {
        assert!(material.contains(needle), "material.wgsl 缺少 {needle}");
    }

    let light = include_str!("../../src/voxel/shaders/top/light.wgsl");
    for needle in [
        "let sun_share = select(1., clamp(day.haze.w, 0., 1.), layered_rain());",
        "if sun_share <= 0. { return 0.; }",
        "if g.sun.y >= 0.5 { return 1.; }",
    ] {
        assert!(light.contains(needle), "light.wgsl 缺少 {needle}");
    }
}
