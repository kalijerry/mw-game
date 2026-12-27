//! 蒸汽时代任务书里要摆的机器，接在传动轴上要真能开工：二档蒸汽机带得动（#5369）。

mod kit;
mod steam_rig;
use steam_rig::{choose, made, place_engine, put, run, SPOT};

#[test]
fn steam_ore_machines_work_from_the_shaft() {
    for (device, input, count, output) in [
        ("base:jig_t3", "sized_iron", 5, "concentrate_iron"),
        ("base:roaster_t3", "concentrate_copper", 8, "roasted_copper"),
        ("base:steam_hammer_t3", "iron_ore", 8, "sized_iron"),
    ] {
        let mut shop = place_engine(device, "base:steam_engine_t2", "steam");
        choose(&mut shop, Some(input), output);
        put(&mut shop, input, count);
        run(&mut shop);
        assert!(made(&shop, output) > 0, "{device} 在传动轴上没出货");
    }
}
