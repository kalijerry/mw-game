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
        off_outline: Vec::new(),
        model: None,
        outfit: None,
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
    p.feet = DVec3::new(4., 12., 4.);
    let [_, hi] = span(&draw(Style::Smith, p, pose));
    assert!(hi.y <= 12.01);
}

#[test]
fn a_person_far_away_has_the_same_shape() {
    let at = |far: f64| {
        let feet = DVec3::new(far + 3.25, 70.5, 6.75 - far);
        let person = Person::standing(1, feet, 0.4);
        let d = draw(Style::Smith, person, Pose::default());
        figure_meshes(&[d], 1).pop().unwrap()
    };
    // 区块边长的整数倍，格内位置不变。
    let far = 99_999_999_984.;
    let (near, away) = (at(0.), at(far));
    assert_eq!(away.key[0] - near.key[0], far as i64 / i64::from(CHUNK));
    let points = |m: &ChunkMesh| m.opaque.vertices.iter().map(|v| v.pos).collect::<Vec<_>>();
    assert_eq!(points(&near), points(&away));
}

use std::f32::consts::FRAC_PI_2;
