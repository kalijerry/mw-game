use super::*;

fn draw(style: Style, person: Person, pose: Pose) -> FigureDraw {
    FigureDraw {
        person,
        pose,
        style,
        tiles: std::array::from_fn(|i| i as u16 + 1),
        block_light: 0,
        sky_light: 255,
        held_outline: Vec::new(),
        model: None,
    }
}

fn span(d: &FigureDraw) -> [Vec3; 2] {
    let mesh = &figure_meshes(std::slice::from_ref(d), 1)[0];
    let points = mesh.opaque.vertices.iter().map(|v| Vec3::from(v.pos));
    points.fold([Vec3::MAX, Vec3::MIN], |[a, b], p| [a.min(p), b.max(p)])
}

#[test]
fn every_style_stands_on_its_feet_and_fits_the_hitbox_height() {
    for style in Style::ALL {
        let d = draw(style, Person::standing(1, Vec3::ONE, 0.), Pose::default());
        let [lo, hi] = span(&d);
        assert!((lo.y - 1.).abs() < 1e-3, "{style:?} 脚底 {}", lo.y);
        assert!(
            (1.7..=1.9).contains(&(hi.y - 1.)),
            "{style:?} 高 {}",
            hi.y - 1.
        );
    }
}

#[test]
fn face_follows_the_look_and_hangs_down_on_the_far_side_of_a_ring() {
    let mut p = Person::standing(1, Vec3::new(4., 4., 4.), FRAC_PI_2);
    let pose = Pose {
        yaw: FRAC_PI_2,
        ..Pose::default()
    };
    let face = super::super::style::Tile::Face as u16 + 1;
    let mesh = &figure_meshes(&[draw(Style::Smith, p, pose)], 1)[0];
    let front = mesh.opaque.vertices.iter().find(|v| v.tile == face);
    assert!(front.unwrap().pos[0] > 4., "朝东时脸在东边");
    p.turn = Quat::from_rotation_z(std::f32::consts::PI);
    p.feet = Vec3::new(4., 12., 4.);
    let [_, hi] = span(&draw(Style::Smith, p, pose));
    assert!(hi.y <= 12.01);
}

use std::f32::consts::FRAC_PI_2;
