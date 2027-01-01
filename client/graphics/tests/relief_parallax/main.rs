//! 视差遮蔽与自阴影的离线确定性校验。
//!
//! 核对着色器源码契约、各档回退与步数上限，并用与着色器同式的参考实现验证
//! 格角误差、重复边缘、平底几何偏移、细棱跨层过渡及像素/连续面差异。
mod common;
mod pixel_ref;
mod smooth_ref;

use common::{wgsl_const, HeightMips, RELIEF_WGSL, SMOOTH_WGSL};
use mw_graphics::voxel::pack::{ShaderPack, Tier, BUILTIN_HIGH, BUILTIN_TOP};
use pixel_ref::{relief_sun_ref, sink_ref};
use smooth_ref::{sink_smooth_ref, sun_smooth_ref};
use wgpu::naga::front::wgsl;
use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

fn fn_body<'a>(src: &'a str, header: &str) -> &'a str {
    let start = src
        .find(header)
        .unwrap_or_else(|| panic!("missing {header}"));
    let rest = &src[start..];
    // 只认顶层右括号，括号后可以是 LF、CRLF 或文件末尾。
    let end = rest.find("\n}").expect("shader function should end");
    &rest[..end]
}

fn dir(el_deg: f32, az_deg: f32) -> [f32; 3] {
    let (th, ph) = (el_deg.to_radians(), az_deg.to_radians());
    [th.sin() * ph.cos(), th.sin() * ph.sin(), -th.cos()]
}

#[test]
fn shaders_keep_two_paths_fallbacks_and_budgets() {
    assert_eq!(wgsl_const(RELIEF_WGSL, "RELIEF_STEPS"), 48.);
    assert_eq!(wgsl_const(RELIEF_WGSL, "RELIEF_SUN_STEPS"), 24.);
    for (src, s, u) in [(BUILTIN_HIGH, 36., 8.), (BUILTIN_TOP, 72., 12.)] {
        assert_eq!(
            (
                wgsl_const(src, "SMOOTH_STEPS"),
                wgsl_const(src, "SMOOTH_SUN_STEPS")
            ),
            (s, u)
        );
    }
    assert!(SMOOTH_WGSL.contains("fn level_for(wide: f32, finest: i32) -> f32"));
    assert!(SMOOTH_WGSL.contains("fn hollow_smooth(p: vec2<f32>, tile: u32, level: f32) -> f32"));
    assert_eq!(
        fn_body(SMOOTH_WGSL, "fn sink_smooth(")
            .matches("hollow_smooth(")
            .count(),
        2
    );
    assert_eq!(
        fn_body(SMOOTH_WGSL, "fn relief_sun_smooth(")
            .matches("hollow_smooth(")
            .count(),
        1
    );
    assert!(fn_body(RELIEF_WGSL, "fn sink(").contains("-vec2<f32>(turn)"));
    assert!(fn_body(RELIEF_WGSL, "fn relief_sun(").contains("next <= next.yx + corner"));
    for tier in [Tier::Low, Tier::Medium, Tier::High, Tier::Top, Tier::Cinema] {
        let src = ShaderPack::builtin_for(tier).compiled(true);
        let module = wgsl::parse_str(&src).expect("parse wgsl");
        Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .expect("validate wgsl");
    }
}

#[test]
fn cinema_increases_only_the_near_grazing_budget() {
    let src = ShaderPack::builtin_for(Tier::Cinema).compiled(true);
    assert_eq!(wgsl_const(&src, "SMOOTH_STEPS"), 72.);
    assert_eq!(wgsl_const(&src, "SMOOTH_SUN_STEPS"), 12.);
    let lf = src.replace("\r\n", "\n");
    for text in [&lf, &lf.replace('\n', "\r\n")] {
        let eye = fn_body(text, "fn sink_smooth(");
        let sun = fn_body(text, "fn relief_sun_smooth(");
        // 增加近处掠射角下的迭代上限，不在循环里多读高度图。
        assert_eq!(eye.matches("hollow_smooth(").count(), 2);
        assert_eq!(sun.matches("hollow_smooth(").count(), 1);
        for body in [eye, sun] {
            assert!(body.contains("g.physical.w * smoothstep(0.5, 1., shrink)"));
            assert!(body.contains(", lean)"));
        }
        assert!(eye.contains("SMOOTH_STEPS * (1. + boost)"));
        assert!(eye.contains("6., budget)"));
        assert!(sun.contains("k <= budget;"));
    }
}

#[test]
fn pixel_corners_edges_and_fallbacks_stay_stable() {
    let mut data = vec![199u8; 16 * 16];
    for y in 0..16 {
        for x in 0..16 {
            if y % 4 == 3 {
                continue;
            }
            if y % 8 < 3 && x != 7 && x != 15 {
                data[y * 16 + x] = 247;
            } else if y % 8 >= 4 && x != 3 && x != 11 {
                data[y * 16 + x] = 251;
            }
        }
    }
    let mips = HeightMips::from_bytes(16, data);
    let d = dir(85., 45.);
    let l = [-d[0], -d[1], -d[2]];
    let hit = sink_ref(&mips, [6.5 / 16., 1.5 / 16.], d, 1.);
    assert_eq!(hit.wall, [-1., -1.]);
    assert_eq!(relief_sun_ref(&mips, &hit, l, 1.).0, 1.);
    let mut pillar = vec![128u8; 16 * 16];
    pillar[15] = 255;
    let mp = HeightMips::from_bytes(16, pillar);
    let graze = sink_ref(&mp, [15.5 / 16., 15.5 / 16.], dir(65., 45.), 1.);
    let near = sink_ref(&mp, [(15.5 + 1e-5) / 16., 15.5 / 16.], dir(65., 45.), 1.);
    let off = sink_ref(&mp, [(15.5 - 0.01) / 16., 15.5 / 16.], dir(65., 45.), 1.);
    assert_eq!((graze.wall, near.wall), ([0., 0.], [0., 0.]));
    assert_ne!(off.wall, [0., 0.]);
    let wrapped = sink_ref(&mips, [6.5 / 16. + 8., 1.5 / 16. - 1.], d, 1.);
    assert!(
        (wrapped.uv[0] - 8. - hit.uv[0]).abs() < 1e-4
            && (wrapped.uv[1] + 1. - hit.uv[1]).abs() < 1e-4
    );
    let zero = HeightMips::from_bytes(16, vec![0; 256]);
    let flat = sink_ref(&zero, [0.37, 0.61], d, 1.);
    assert_eq!(
        (flat.deep, flat.wall, relief_sun_ref(&zero, &flat, l, 1.).0),
        (0., [0., 0.], 1.)
    );
    // 像素路径保留直立侧壁，连续高度路径无侧壁。
    let smooth_step = sink_smooth_ref(&mips, [6.5 / 16., 1.5 / 16.], d, 1., 1. / 16., 72., false);
    assert_eq!(smooth_step.wall, [0., 0.]);
}

#[test]
fn smooth_lod_transitions_flat_offsets_and_caps_hold() {
    let flat = HeightMips::from_bytes(256, vec![139; 256 * 256]);
    let straight = sink_smooth_ref(&flat, [0.5, 0.5], [0., 0., -1.], 1., 1. / 256., 72., false);
    assert_eq!(straight.uv, [0.5, 0.5]);
    assert!((flat.level_for(1.4143 / 256., 0) - flat.level_for(1.4141 / 256., 0)).abs() < 1e-3);
    let d80 = dir(80., 20.);
    let g80 = sink_smooth_ref(&flat, [0.5, 0.5], d80, 1., 1. / 256., 72., false);
    let expect = g80.deep * d80[0].hypot(d80[1]) / (-d80[2]).max(0.16);
    assert!(((g80.uv[0] - 0.5).hypot(g80.uv[1] - 0.5) - expect).abs() < 1e-5);
    let mut ridge = vec![1u8; 256 * 256];
    for y in 0..256 {
        ridge[y * 256 + 160] = 255;
        ridge[y * 256 + 161] = 255;
    }
    let mr = HeightMips::from_bytes(256, ridge);
    let hits_at = |el: f32| {
        let d = dir(el, 0.);
        (0..50)
            .filter(|&i| {
                let sx = 160. - el.to_radians().tan() * 0.05 * 256. + (i as f32 - 25.) * 0.04;
                sink_smooth_ref(&mr, [sx / 256., 0.5], d, 1., 1. / 256., 72., false).deep < 0.13
            })
            .count()
    };
    let (before, after) = (hits_at(80.0), hits_at(80.05));
    assert!(
        before > 0 && after > 0 && before.abs_diff(after) <= 4,
        "{before} -> {after}"
    );
    // 渗水面（草皮）不做陡壁回退。
    let cliff = sink_smooth_ref(
        &mr,
        [158. / 256., 0.5],
        dir(80., 0.),
        1.,
        1. / 256.,
        72.,
        false,
    );
    let turf = sink_smooth_ref(
        &mr,
        [158. / 256., 0.5],
        dir(80., 0.),
        1.,
        1. / 256.,
        72.,
        true,
    );
    let raw_u = 158. / 256. + cliff.deep * 80f32.to_radians().tan();
    assert!((turf.uv[0] - raw_u).abs() < 1e-5);
    for (cap, sun_cap) in [(24., 6.), (36., 8.), (72., 12.)] {
        for el in [0., 60., 80., 86.] {
            for shrink in [0., 0.5, 1.] {
                let h =
                    sink_smooth_ref(&mr, [0.3, 0.4], dir(el, 37.), shrink, 1. / 256., cap, false);
                let (sun, sr) =
                    sun_smooth_ref(&mr, &h, [0.99993, 0., 0.011], shrink, 1. / 256., sun_cap);
                assert!(h.reads <= cap as usize + 1 && sr <= sun_cap as usize);
                assert!(h.deep.is_finite() && (0. ..=1.).contains(&sun));
            }
        }
    }
    assert_eq!(
        sun_smooth_ref(&mr, &g80, [0.99998, 0., 0.005], 1., 1. / 256., 12.).0,
        1.
    );
    assert_eq!(
        sun_smooth_ref(&mr, &g80, [0., 0., 1.], 1., 1. / 256., 12.).0,
        1.
    );
    assert_eq!(
        sink_smooth_ref(&mr, [0.3, 0.4], d80, 0., 1. / 256., 72., false).deep,
        0.
    );
}
