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
    // 来历卡最多十格：实验产物以四舱和补给为主，发射场只留台架、控制台和推进剂，
    // 塔架和运输车在舱段返回件的来历里已经列过。
    needs.retain(|n| !matches!(*n, "launch_tower_t6" | "crawler_dock_t6"));
    needs.extend(modules.map(|(_, ship)| ship));
    needs.extend(["orb_power_ship", "orb_ice_ship"]);
    add("orb_crystal", "orb_crystal_ship", &needs);
    add("orb_fiber", "orb_fiber_ship", &needs);
    add("orb_alloy", "orb_alloy_ship", &needs);
}
