//! 熄焦、煤气净化、烧结和水淬渣：每道新工序吃上一道的产物。数量照 `data/coke_chem.json` 手算（暂定值）。

mod kit;
mod steam_rig;
use kit::{fill, out_tank};
use steam_rig::{choose, made, place, put, run, tank, SPOT};

#[test]
fn red_coke_is_doused_or_cooled_dry_for_steam() {
    let mut shop = place("base:quench_tower");
    put(&mut shop, "hot_coke", 4);
    fill(&mut shop, SPOT, 0, "water", 500);
    run(&mut shop);
    assert_eq!(made(&shop, "coke"), 4);

    let mut shop = place("base:dry_quencher");
    put(&mut shop, "hot_coke", 4);
    fill(&mut shop, SPOT, 0, "water", 1_000);
    run(&mut shop);
    assert_eq!(made(&shop, "coke"), 4);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("steam", 1_000));
}

#[test]
fn washing_the_gas_recovers_sulfur_and_ammonia_and_feeds_the_stove_with_less() {
    let mut shop = place("base:gas_scrubber");
    fill(&mut shop, SPOT, 0, "coal_gas", 1_200);
    fill(&mut shop, SPOT, 1, "water", 500);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("clean_coal_gas", 1_000));
    assert_eq!(out_tank(&shop, SPOT, 1), tank("ammonia", 100));
    assert_eq!(made(&shop, "powder_sulfur"), 1);

    let mut shop = place("base:hot_stove");
    fill(&mut shop, SPOT, 0, "clean_coal_gas", 300);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("hot_blast", 1_200));
}

#[test]
fn sinter_gives_more_iron_and_its_slag_ends_up_as_cement() {
    let mut shop = place("base:sinter_machine");
    choose(&mut shop, Some("iron_ore"), "sinter");
    for (k, n) in [("iron_ore", 6), ("limestone", 2), ("coke", 1)] {
        put(&mut shop, k, n);
    }
    fill(&mut shop, SPOT, 0, "coal_gas", 200);
    run(&mut shop);
    assert_eq!(made(&shop, "sinter"), 8);

    let mut shop = place("base:iron_blast_furnace");
    choose(&mut shop, Some("sinter"), "molten_iron");
    put(&mut shop, "sinter", 8);
    put(&mut shop, "coke", 2);
    fill(&mut shop, SPOT, 0, "hot_blast", 1_200);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("molten_iron", 750));

    let mut shop = place("base:slag_granulator");
    put(&mut shop, "slag", 4);
    fill(&mut shop, SPOT, 0, "water", 1_000);
    run(&mut shop);
    assert_eq!(made(&shop, "granulated_slag"), 4);

    let mut shop = place("base:tunnel_kiln");
    choose(&mut shop, Some("granulated_slag"), "cement");
    put(&mut shop, "granulated_slag", 3);
    put(&mut shop, "limestone", 1);
    fill(&mut shop, SPOT, 0, "coal_gas", 200);
    run(&mut shop);
    assert_eq!(made(&shop, "cement"), 4);
}
