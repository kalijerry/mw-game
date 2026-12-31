//! 高级镜头：遮挡、出画、无光、开关独立、分辨率、时间平滑和点扩散守恒。没有离屏设备时跳过。
mod optics_support;

use mw_graphics::caps::Level;
use mw_graphics::lens::LensSettings;
use mw_graphics::optics::Optics;
use optics_support::*;

const SIZE: [u32; 2] = [320, 180];
const SUN: [f32; 3] = [8., 7., 5.];
const LAMP: [f32; 3] = [12., 8., 4.];

fn sky_only() -> Optics {
    Optics {
        flare: 1.,
        ghosts: 1.,
        ..Optics::default()
    }
}

fn mean(rig: &mut Rig, scene: &Scene, optics: Optics) -> f32 {
    rig.reset();
    rig.frame(scene, optics, 16.).map_or(0., |i| i.mean())
}

fn night() -> Scene {
    Scene::dark(SIZE)
        .lamp([0.3, 0.4], LAMP)
        .lamp([0.7, 0.6], [3., 6., 12.])
}

#[test]
fn no_light_adds_exactly_nothing() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let mut scene = Scene::dark(SIZE).sun([0.4, 0.3], [0.; 3]);
    scene.color.data.fill([0.2, 0.3, 0.4]);
    let out = rig.frame(&scene, all(1.), 16.).unwrap();
    assert!(out.is_black());
}

#[test]
fn walls_and_the_screen_edge_dim_the_sun() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let scene = Scene::dark(SIZE).sun([0.4, 0.4], SUN);
    let open = mean(&mut rig, &scene, sky_only());
    assert!(open > 0.);

    let mut half = scene.clone();
    half.walls.push([0., 0.4, 1., 1.]);
    let half = mean(&mut rig, &half, sky_only());
    assert!(half > open * 0.2 && half < open * 0.8, "{half} {open}");

    let mut hidden = scene.clone();
    hidden.walls.push([0., 0., 1., 1.]);
    assert_eq!(mean(&mut rig, &hidden, sky_only()), 0.);

    // 刚出画还有一点，走远了和背对着都没有。
    let flare = Optics {
        flare: 1.,
        ..Optics::default()
    };
    let inside = mean(&mut rig, &Scene::dark(SIZE).sun([0.99, 0.5], SUN), flare);
    let just_out = mean(&mut rig, &Scene::dark(SIZE).sun([1.03, 0.5], SUN), flare);
    assert!(just_out > 0. && just_out < inside);
    let far = Scene::dark(SIZE).sun([1.4, 0.5], SUN);
    assert_eq!(mean(&mut rig, &far, flare), 0.);
    let mut behind = scene;
    behind.sky[0].at = None;
    assert_eq!(mean(&mut rig, &behind, sky_only()), 0.);
}

#[test]
fn visibility_follows_time_not_frame_rate() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let open = Scene::dark(SIZE).sun([0.4, 0.4], SUN);
    let mut hidden = open.clone();
    hidden.walls.push([0., 0., 1., 1.]);
    let flare = Optics {
        flare: 1.,
        ..Optics::default()
    };
    let mut after = |steps: u32| {
        rig.reset();
        let first = rig.frame(&open, flare, 16.).unwrap().mean();
        let mut last = first;
        for _ in 0..steps {
            last = rig
                .frame(&hidden, flare, 160. / steps as f32)
                .unwrap()
                .mean();
        }
        last / first
    };
    let (fast, slow) = (after(10), after(2));
    // 两个时间常数之后还剩约七分之一。
    assert!(fast > 0.08 && fast < 0.2, "{fast}");
    assert!((fast - slow).abs() < 0.01, "{fast} {slow}");
}

#[test]
fn items_add_up_so_none_disturbs_another() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let scene = night().sun([0.55, 0.3], SUN);
    let together = rig.frame(&scene, all(1.), 16.).unwrap();
    let mut sum = Image::new(together.size, [0.; 3]);
    for i in 0..8 {
        let mut v = [0.; 8];
        v[i] = 1.;
        let [flare, ghosts, light_spots, starburst, halo, dirt, haze_glare, point_spread] = v;
        let one = Optics {
            flare,
            ghosts,
            light_spots,
            starburst,
            halo,
            dirt,
            haze_glare,
            point_spread,
        };
        rig.reset();
        let out = rig.frame(&scene, one, 16.).unwrap();
        assert!(!out.is_black(), "第 {i} 项什么也没画");
        for (s, o) in sum.data.iter_mut().zip(out.data) {
            *s = std::array::from_fn(|c| s[c] + o[c]);
        }
    }
    for (a, b) in together.data.iter().zip(&sum.data) {
        for c in 0..3 {
            let allow = 0.01 + 0.02 * a[c].abs();
            assert!((a[c] - b[c]).abs() < allow, "{a:?} {b:?}");
        }
    }
}

#[test]
fn many_lamps_are_just_the_sum_of_each() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let spread = Optics {
        light_spots: 1.,
        starburst: 1.,
        halo: 1.,
        haze_glare: 1.,
        ..Optics::default()
    };
    let spots = [[0.2, 0.3], [0.5, 0.7], [0.8, 0.4], [0.35, 0.8], [0.65, 0.2]];
    let mut every = Scene::dark(SIZE);
    let mut sum = 0.;
    for at in spots {
        every = every.lamp(at, LAMP);
        sum += mean(&mut rig, &Scene::dark(SIZE).lamp(at, LAMP), spread);
    }
    let together = mean(&mut rig, &every, spread);
    assert!((together / sum - 1.).abs() < 0.08, "{together} {sum}");
}

#[test]
fn a_larger_window_shows_the_same_picture() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let scene = |size| {
        Scene::dark(size)
            .lamp([0.3, 0.4], LAMP)
            .sun([0.7, 0.3], SUN)
    };
    let small = rig.frame(&scene(SIZE), all(1.), 16.).unwrap();
    // 不重装：改了尺寸，各步自己重建贴图。
    let large = rig
        .frame(&scene(SIZE.map(|v| v * 2)), all(1.), 16.)
        .unwrap();
    assert!((large.mean() / small.mean() - 1.).abs() < 0.15);
    // 光环、鬼影、眩光所在的几处，亮度对得上。
    for uv in [
        [0.3, 0.55],
        [0.36, 0.4],
        [0.44, 0.62],
        [0.7, 0.3],
        [0.5, 0.5],
    ] {
        let around = |image: &Image| {
            let mut sum = 0.;
            for y in -3..=3 {
                for x in -3..=3 {
                    let at = [uv[0] + x as f32 / 320., uv[1] + y as f32 / 180.];
                    sum += image.at(at)[1] / 49.;
                }
            }
            sum
        };
        let (a, b) = (around(&small), around(&large));
        assert!((a - b).abs() < 0.015 + 0.25 * a.abs(), "{uv:?} {a} {b}");
    }
}

#[test]
fn quality_changes_cost_not_strength() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let scene = night().sun([0.55, 0.3], SUN);
    let mut settings = LensSettings {
        optics: all(1.),
        ..LensSettings::default()
    };
    let top = rig.frame_with(&scene, settings, 16.).unwrap();
    settings.quality = Level::Low;
    let low = rig.frame_with(&scene, settings, 16.).unwrap();
    assert_eq!(top.size, low.size);
    let ratio = low.mean() / top.mean();
    assert!(ratio > 0.7 && ratio < 1.4, "{ratio}");
}

#[test]
fn point_spread_moves_light_without_making_it() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let mut scene = Scene::dark(SIZE);
    scene.color.data.fill([0.05; 3]);
    let scene = scene.lamp([0.4, 0.5], LAMP).lamp([0.62, 0.45], LAMP);
    let only = Optics {
        point_spread: 4.,
        ..Optics::default()
    };
    let out = rig.frame(&scene, only, 16.).unwrap();
    let flat = || out.data.iter().flatten();
    let gained: f32 = flat().filter(|v| **v > 0.).sum();
    let lost: f32 = -flat().filter(|v| **v < 0.).sum::<f32>();
    assert!(gained > 1., "{gained}");
    assert!((gained - lost).abs() < 0.08 * gained, "{gained} {lost}");
    // 按合成时的双线性放大逐像素核对，加上去之后不低于 0。
    let [w, h] = out.size.map(|v| v as i32);
    let fetch = |x: i32, y: i32| out.data[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    for (i, base) in scene.color.data.iter().enumerate() {
        let x = ((i as u32 % SIZE[0]) as f32 + 0.5) / 2. - 0.5;
        let y = ((i as u32 / SIZE[0]) as f32 + 0.5) / 2. - 0.5;
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        for (c, base) in base.iter().enumerate() {
            let top = fetch(ix, iy)[c] * (1. - fx) + fetch(ix + 1, iy)[c] * fx;
            let low = fetch(ix, iy + 1)[c] * (1. - fx) + fetch(ix + 1, iy + 1)[c] * fx;
            assert!(base + top * (1. - fy) + low * fy >= 0.);
        }
    }
}

#[test]
fn without_depth_only_sun_items_stop() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let mut scene = night().sun([0.5, 0.3], SUN);
    scene.depth = false;
    assert_eq!(mean(&mut rig, &scene, sky_only()), 0.);
    let halo = Optics {
        halo: 1.,
        ..Optics::default()
    };
    assert!(mean(&mut rig, &scene, halo) > 0.);
}

#[test]
fn broken_values_and_no_exposure_stay_finite() {
    let Some(mut rig) = Rig::new(Default::default()) else {
        return;
    };
    let mut scene = night().sun([0.5, 0.3], [f32::INFINITY, f32::NAN, 1e9]);
    scene.color.data[100] = [f32::NAN, f32::INFINITY, -1.];
    scene.color.disc([0.5, 0.8], 0.05, [60000.; 3]);
    scene.exposure = None;
    let out = rig.frame(&scene, all(1.), f32::NAN).unwrap();
    assert!(out.data.iter().flatten().all(|v| v.is_finite()));
}
