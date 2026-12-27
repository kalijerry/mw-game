//! 发射场返回件的来历。舱段返回件只需单次发射，实验产物还要四舱和两种补给。

use super::{Book, Way};

pub(super) fn add(book: &mut Book<'_>) {
    let mut needs = vec![
        "launch_pad_t6",
        "launch_tower_t6",
        "crawler_dock_t6",
        "launch_desk_t6",
        "propellant_can",
    ];
    let modules = [
        ("orb_datum", "orb_hub_ship"),
        ("orb_voltage", "orb_grid_ship"),
        ("orb_pressure", "orb_air_ship"),
        ("orb_blank", "orb_lab_ship"),
    ];
    let mut add = |item, rocket, parts: &[&str]| {
        let mut inputs = parts.to_vec();
        inputs.push(rocket);
        book.add(item, Way::Plant, &inputs, "orbital_station");
    };
    for (returned, ship) in modules {
        add(returned, ship, &needs);
    }
    // 来历卡最多十格：塔架和转运台随发射台一起建，能发出舱段就已经有了，这里不再列。
    needs.retain(|part| !matches!(*part, "launch_tower_t6" | "crawler_dock_t6"));
    needs.extend(modules.map(|(_, ship)| ship));
    needs.extend(["orb_power_ship", "orb_ice_ship"]);
    add("orb_crystal", "orb_crystal_ship", &needs);
    add("orb_fiber", "orb_fiber_ship", &needs);
    add("orb_alloy", "orb_alloy_ship", &needs);
}
