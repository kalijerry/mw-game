//! 宿主划定的保湿区域：区域里的耕地不靠水源也算灌溉到，撤掉就照旧。

use mw_mod_farm::host::SharedSite;
use mw_mod_farm::{FarmSite, Pos};

#[test]
fn beds_inside_a_wet_zone_count_as_irrigated() {
    let site = SharedSite::new();
    let inside = Pos::new(6, 0, -6);
    assert!(!site.irrigated(inside, 0).0);
    site.set_wet_zones(vec![([0, 1, 0], 6)]);
    assert!(site.irrigated(inside, 0).0);
    assert!(!site.irrigated(Pos::new(7, 0, 0), 0).0);
    site.set_wet_zones(Vec::new());
    assert!(!site.irrigated(inside, 0).0);
}
