//! 飞机厂加气囊缝制台和系留吊架：布缝成气囊，配上机身段和部件，出一架飞艇。

mod hall_kit;
mod works_kit;

use works_kit::{raise, TERMINAL};

/// 图纸 534 片气囊布，缝 14 批（112 布、14 树脂出 560）；木架 171 格合 22 个机身段。
/// 部件只给一架的量，所以正好出一架，再多的布也没用。
#[test]
fn cloth_and_fittings_become_one_airship() {
    let row = [
        "air_gasbag_t4",
        "plant_control",
        "plant_power",
        "air_mooring_t4",
        "plant_loader",
        "plant_control",
        "plant_power",
    ];
    let items = [
        ("cloth_white", 64),
        ("cloth_white", 64),
        ("resin", 16),
        ("fuselage_painted", 22),
        ("vehicle_engine", 3),
        ("vehicle_core", 1),
        ("vehicle_burner", 1),
        ("vehicle_fin", 41),
        ("vehicle_propeller", 2),
    ];
    let mut works = raise("plant_terminal_air", &row, &items, &[], 0, ("", 0));
    works.hall.run(500_000);
    let view = works.hall.state.plant_view(works.hall.at(TERMINAL));
    assert_eq!(works.made("vehicle_kit_airship"), 1, "{view:?}");
    assert_eq!(works.made("vehicle_envelope"), 0, "气囊布留在厂里");
}
