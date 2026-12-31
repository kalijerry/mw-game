use super::*;

const BLUE: [u8; 3] = [90, 190, 255];

fn arrow(id: u64, x: f64) -> ActorRenderInstance {
    ActorRenderInstance {
        id,
        kind_name: ARROW_KIND.to_owned(),
        pos: [x, 0., 0.],
        yaw: 0.,
        tilt: [0.; 2],
        half_width: 0.1,
        height: 0.2,
    }
}

fn picked(actors: &[ActorRenderInstance]) -> Vec<(u64, f32)> {
    let mut glows = Glows::default();
    glows.begin(DVec3::ZERO);
    glows.arrows(actors);
    glows.pick().iter().map(|l| (l.id, l.range)).collect()
}

#[test]
fn keeps_the_nearest_in_reach_regardless_of_input_order() {
    let mut arrows: Vec<_> = (0..40).map(|i| arrow(i, i as f64 * 1.3)).collect();
    arrows.push(arrow(99, REACH + 1.));
    let first = picked(&arrows);
    arrows.reverse();
    assert_eq!(picked(&arrows), first);
    assert_eq!(first.len(), LIMIT);
    let nearest = (0..LIMIT as u64).map(|i| source_id(Kind::Arrow, i));
    assert!(first.iter().map(|l| l.0).eq(nearest));
}

#[test]
fn a_pile_is_one_light_but_colour_and_brightness_still_show() {
    let mut glows = Glows::default();
    glows.begin(DVec3::ZERO);
    let at = DVec3::new(3., 0., 0.);
    for id in 0..5 {
        glows.offer(id, at + DVec3::X * 0.1 * id as f64, 14, WHITE, 1.);
    }
    glows.offer(5, at, 14, BLUE, 1.);
    glows.offer(6, at + DVec3::X * 0.5, 15, WHITE, 1.);
    let ids: Vec<u64> = glows.pick().iter().map(|l| l.id).collect();
    assert_eq!(ids, [0, 5, 6]);
}

#[test]
fn arrows_glow_weakly_and_other_actors_do_not() {
    let mut other = arrow(2, 4.);
    other.kind_name = "base:wanderer".to_owned();
    let lit = picked(&[arrow(1, 2.), other]);
    assert_eq!(lit.len(), 1);
    assert_eq!(lit[0].1, f32::from(ARROW_LEVEL) + 1.);
}

#[test]
fn own_hands_are_left_to_the_hand_lamp() {
    let people = [
        Person::standing(0, DVec3::ZERO, 0.),
        Person::standing(7, DVec3::new(5., 0., 0.), 0.),
    ];
    let holding = BTreeMap::from([(0, "a".to_owned()), (7, "a".to_owned())]);
    let off = BTreeMap::from([(7, "b".to_owned())]);
    let mut glows = Glows::default();
    glows.begin(DVec3::ZERO);
    glows.people(&people, &holding, &off, |key| {
        Some((14, if key == "a" { WHITE } else { BLUE }))
    });
    let lights = glows.pick();
    assert_eq!(lights.len(), 2);
    assert!(lights.iter().all(|l| l.at.x == 5. && l.at.y > 1.));
}

#[test]
fn burning_sways_a_little_with_game_time_only() {
    let at = |ms| {
        let mut glows = Glows::default();
        glows.begin(DVec3::ZERO);
        glows.burning(DVec3::ZERO, Vec3::Y, ms);
        glows.pick()[0]
    };
    assert_eq!(at(1234).intensity, at(1234).intensity);
    let levels: Vec<f32> = (0..100).map(|i| at(i * 37).intensity).collect();
    assert!(levels.iter().all(|v| (v - 1.).abs() <= 0.0801));
    assert!(levels.iter().any(|v| (v - 1.).abs() > 0.03));
}
