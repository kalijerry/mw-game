//! 看向白墙，红墙在旁边。只交给光栅器白墙，红墙的颜色只能经由网格传递。
use super::lab::{floor, mean, Lab};
use super::lamp::room;
use mw_graphics::voxel::gi::Sampling;

fn corner(red: bool) -> impl Fn(usize, usize, usize) -> (u16, u8) {
    move |x, y, z| match (x, y, z) {
        (_, 0, _) | (_, 1..=7, 12) => (1, 0),
        (2, 1..=7, 2..=11) if red => (2, 0),
        _ => (0, 15),
    }
}

fn tint(light: &[[f32; 3]]) -> f32 {
    assert!(!light.is_empty());
    let [r, g, _] = mean(light);
    r - g
}

#[test]
fn white_wall_receives_color_and_loses_it_on_the_first_frame_after_removal() {
    let mut wall = floor(3., 13.);
    for v in &mut wall.opaque.vertices {
        v.pos = [v.pos[0], if v.pos[2] < 8. { 1. } else { 8. }, 12.];
        v.normal = 5;
    }
    let Some(mut lab) = Lab::configured(wall, Some(Sampling::default())) else {
        return;
    };
    lab.build(corner(false));
    let bare = tint(&lab.settle(20));
    lab.build(corner(true));
    let spill = tint(&lab.settle(32)) - bare;
    lab.build(corner(false));
    let residual = tint(&lab.frame()) - bare;
    eprintln!("相邻白墙溢色 {spill}，拆除后一帧差值 {residual}");
    assert!(spill > 0.003);
    assert!(residual < spill * 0.25);
}

#[test]
fn full_resolution_eight_directions_and_lamp_cut() {
    let sampling = Sampling {
        samples: 8,
        full: true,
        ..Default::default()
    };
    let Some(mut lab) = Lab::configured(floor(2., 14.), Some(sampling)) else {
        return;
    };
    lab.build_lit(room(true));
    let light = lab.settle(20);
    let on = mean(&light)[0];
    assert!(light.len() > 128 * 80);
    assert!(on > 0.005);
    // 内容相同的重传要保留历史。单独灭灯没有改变遮挡几何，也必须让受光重新计算。
    let before = lab.revision;
    lab.build_lit(room(true));
    assert_eq!(lab.frame().len(), light.len());
    assert_eq!(lab.revision, before);
    lab.build_lit(room(false));
    let off = lab.frame();
    assert_eq!(lab.revision[0], before[0]);
    assert_ne!(lab.revision[1], before[1]);
    assert_eq!(off.len(), light.len());
    assert!(off.iter().flatten().all(|&v| v < 0.001));
    let moved = lab.frame_at(11.);
    assert!(!moved.is_empty());
    assert!(moved.iter().flatten().all(|&v| v < 0.001));
}

#[test]
fn one_direction_unfiltered_has_a_bounded_response_in_the_shade() {
    let sampling = Sampling {
        samples: 1,
        multi: false,
        denoise: false,
        bleed: 0,
        ..Default::default()
    };
    let Some(mut lab) = Lab::configured(floor(2., 14.), Some(sampling)) else {
        return;
    };
    lab.build(super::wall(2));
    let outside = lab.settle(16);
    assert!(outside.len() <= 128 * 80);
    assert!(mean(&outside)[1] > 0.01);
    lab.build_lit(room(false));
    let dark = lab.frame();
    assert_eq!(outside.len(), dark.len());
    assert!(dark.iter().flatten().all(|&v| v < 0.001));
}
