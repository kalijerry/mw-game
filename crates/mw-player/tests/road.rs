//! 两档路面：比平地快，起步和刹车不变。

use mw_player::{PlayerConfig, Surface};

#[test]
fn roads_only_change_top_speed() {
    let c = PlayerConfig::default();
    let plain = c.surface(Surface::Plain);
    let road = c.surface(Surface::Road);
    let paved = c.surface(Surface::PavedRoad);
    assert!(plain.speed < road.speed && road.speed < paved.speed);
    for s in [road, paved] {
        assert_eq!((s.accel, s.friction), (plain.accel, plain.friction));
    }
}
