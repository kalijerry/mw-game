use super::map_draw::{full_rect, PIXEL};
use super::tests::rig;
use mw_play::docks::DockPoint;

fn dock(x: f64, z: f64) -> DockPoint {
    DockPoint {
        number: 1,
        name_key: "structure.dock.star_forge_platform",
        feet: glam::DVec3::new(x, 64., z),
        up: glam::Vec3::Y,
        powered: true,
    }
}

#[test]
fn a_dock_off_the_map_is_clickable_at_the_edge() {
    let (mut o, ..) = rig();
    let here = glam::DVec3::new(10.5, 64., -3.2);
    let screen = (800., 600.);
    let (x, _, w, h) = full_rect(screen);
    let far = dock(here.x + 100_000., here.z);
    o.docks = vec![far.clone()];
    assert_eq!(o.dock_at_hover(screen, here), None, "鼠标不在地图上");
    let (_, y, ..) = full_rect(screen);
    o.map.hover = Some((x + w - 10., y + h / 2.));
    assert_eq!(o.dock_at_hover(screen, here), Some(far));
    o.map.hover = Some((x + w / 2., y + h / 2.));
    assert_eq!(o.dock_at_hover(screen, here), None);
}

#[test]
fn a_dock_far_from_the_origin_is_clicked_where_it_is_drawn() {
    let (mut o, ..) = rig();
    let screen = (800., 600.);
    let (x, y, w, h) = full_rect(screen);
    for far in [0., 99_999_999_000., -99_999_999_000.] {
        let here = glam::DVec3::new(far + 10.5, 64., -far - 3.5);
        let near = dock(here.x + 60., here.z - 40.);
        o.docks = vec![near.clone()];
        let at = |dx: f32, dz: f32| Some((x + w / 2. + dx * PIXEL, y + h / 2. + dz * PIXEL));
        o.map.hover = at(60., -40.);
        assert_eq!(o.dock_at_hover(screen, here), Some(near), "{far}");
        o.map.hover = at(80., -40.);
        assert_eq!(o.dock_at_hover(screen, here), None, "{far}");
    }
}
