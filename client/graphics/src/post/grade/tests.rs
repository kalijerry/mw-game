//! 曲线边界、低亮度平台与恒等旁路。
use super::*;

#[test]
fn monotone_segments_with_plateaus_and_steep_steps() {
    for input in [
        [0, 10, 25, 50, 75, 90, 100],
        [0, 0, 0, 100, 100, 100, 100],
        [1, 2, 75, 75, 75, 99, 100],
        [100, 2, 4, 11, 130, 93, -4],
    ] {
        let mut prev = 0.;
        for [a, b, c, d] in curve::coefficients(input) {
            for i in 0..=256 {
                let t = i as f32 / 256.;
                let value = ((a * t + b) * t + c) * t + d;
                assert!((-1e-6..=1. + 1e-6).contains(&value));
                assert!(value + 1e-6 >= prev);
                prev = value;
            }
        }
    }
}

#[test]
fn bypass_and_wheel_luma() {
    let mut p = GradeSettings::default();
    p.basic[3] = 71;
    p.zones[0][0] = 80;
    p.split[1][0] = 160;
    assert_eq!(p.mask(), 0);
    p.basic[0] = 60;
    p.zones[1][1] = 50;
    p.hsl[4][0] = 90;
    p.levels[1][0] = 180;
    p.curve[2] = 30;
    p.split[0][1] = 60;
    p.saturation = 80;
    assert_eq!(p.mask(), 127);
    for i in 0..7 {
        p.enabled = std::array::from_fn(|k| k == i);
        assert_eq!(p.mask(), 1 << i);
    }
    p.enabled = [false; 7];
    assert_eq!(p.mask(), 0);
    for h in 0..360 {
        let [r, g, b, _] = wheel([h, 100]);
        assert!((0.2126 * r + 0.7152 * g + 0.0722 * b).abs() < 1e-6);
    }
}

#[test]
fn all_stages_reach_the_offscreen_composite() {
    use crate::device::Screen;
    use crate::post::look::{cube::parse_cube_lut, tests::render_rgb, LookSettings};
    use crate::post::{Look, Post};
    use crate::upscale::Method;
    let Ok(s) = Screen::open(None, [64, 64], false, Method::General) else {
        return;
    };
    let mut post = Post::new(&s.device, &s.queue, wgpu::TextureFormat::Rgba8Unorm);
    let base = Look {
        bloom: 0.,
        metering: false,
        ..Default::default()
    };
    let draw = |post: &mut Post, ext: &LookSettings| {
        render_rgb(post, &s, base, ext, [0.45, 0.2, 0.12])[32 * 64 + 32]
    };
    let mut ext = LookSettings::default();
    let plain = draw(&mut post, &ext);
    assert!(post.look_pass.is_none());
    // 线性值 0.5 绕 0.25 加倍到 0.75，先映射再做显示域伽马。交换位置就不再满足此式。
    ext.grade.basic[2..4].copy_from_slice(&[200, 25]);
    ext.grade.levels[1][0] = 200;
    let mapped = render_rgb(&mut post, &s, base, &ext, [0.5; 3])[32 * 64 + 32];
    let expected = ((1. - (-0.75_f32 * 1.25).exp()).sqrt().sqrt() * 255.).round() as u8;
    assert!(mapped.into_iter().all(|v| v.abs_diff(expected) <= 1));
    ext.grade = GradeSettings::default();
    ext.grade.basic[0] = 90;
    ext.grade.zones = [[230, 80]; 3];
    ext.grade.hsl = [[90, 0, 0]; 8];
    ext.grade.levels[1][0] = 155;
    ext.grade.curve = [0, 25, 50, 85, 90, 95, 100];
    ext.grade.split = [[300, 100]; 2];
    ext.grade.cdl[0][0] = 0;
    for i in 0..7 {
        ext.grade.enabled = std::array::from_fn(|k| k == i);
        let px = draw(&mut post, &ext);
        assert_ne!(px, plain, "第 {} 段没有生效", i + 1);
        if i == 5 {
            let y = |p: [u8; 3]| {
                0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])
            };
            assert!((y(px) - y(plain)).abs() <= 1.);
        }
    }
    // 常量色表覆盖所有上游结果，只有最后一段能够改变表中颜色。
    let table = "LUT_3D_SIZE 2\n".to_owned() + &"1 0.5 0.25\n".repeat(8);
    post.set_cube_lut(Some(parse_cube_lut(&table).unwrap()));
    ext.lut_strength = 1.;
    ext.grade.enabled = [true; 7];
    let [r, g, b] = draw(&mut post, &ext);
    assert_eq!(r, 0);
    assert!(g.abs_diff(128) <= 1 && b.abs_diff(64) <= 1);
    ext.grade.enabled = [false; 7];
    ext.lut_strength = 0.;
    assert_eq!(draw(&mut post, &ext), plain);
    assert!(post.look_pass.is_none());
}
