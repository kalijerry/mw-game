//! 裂解深度、塑料牌号、固化与层压、稀有气体、低温和废塑料热解。
//!
//! 每道工序放一台真机器、通电、只喂上游做出来的料，产物记进同一本账再喂给下一道。

mod bench;

use bench::stock::{run, Stock};

const CHEM: &str = "base:chem_controller_t2";
const CASTER: &str = "base:caster_t2";
const TOWER: &str = "base:tower_controller_t3";
const ASSEMBLER: &str = "base:assembler_t2";

fn chem(s: &mut Stock, inputs: &[(&str, u32)], key: &str) {
    run(s, CHEM, 2, inputs, key, 1);
}

fn cast(s: &mut Stock, inputs: &[(&str, u32)], key: &str, times: u32) {
    run(s, CASTER, 2, inputs, key, times);
}

fn assemble(s: &mut Stock, inputs: &[(&str, u32)], key: &str) {
    run(s, ASSEMBLER, 2, inputs, key, 1);
}

#[test]
fn mild_cracking_leans_to_propylene_and_deep_to_ethylene() {
    let mut s = Stock::default();
    s.add("naphtha", 1000);
    s.add("water", 1250);
    s.add("liquid_nitrogen", 200);
    chem(
        &mut s,
        &[("naphtha", 500), ("water", 250)],
        "cracked_gas_mild",
    );
    let mild = [("cracked_gas_mild", 1000), ("liquid_nitrogen", 100)];
    chem(&mut s, &mild, "cold_gas_mild");
    run(&mut s, TOWER, 3, &[("cold_gas_mild", 1000)], "propylene", 1);
    assert_eq!((s.has("ethylene"), s.has("propylene")), (250, 550));
    chem(
        &mut s,
        &[("naphtha", 500), ("water", 1000)],
        "cracked_gas_deep",
    );
    let deep = [("cracked_gas_deep", 1000), ("liquid_nitrogen", 100)];
    chem(&mut s, &deep, "cold_gas_deep");
    run(&mut s, TOWER, 3, &[("cold_gas_deep", 1000)], "ethylene", 1);
    assert_eq!((s.has("ethylene"), s.has("propylene")), (900, 650));
}

#[test]
fn each_grade_has_its_own_use_and_plastics_go_back_to_naphtha() {
    let mut s = Stock::default();
    s.add("ethylene", 2250);
    s.add("hydrogen", 200);
    s.add("propylene", 750);
    chem(&mut s, &[("ethylene", 1000)], "ldpe_melt");
    cast(&mut s, &[("ldpe_melt", 250)], "film_polyethylene", 4);
    chem(
        &mut s,
        &[("ethylene", 1000), ("hydrogen", 200)],
        "hdpe_melt",
    );
    cast(&mut s, &[("hdpe_melt", 250)], "pipe_polyethylene", 4);
    let co = [("propylene", 750), ("ethylene", 250)];
    chem(&mut s, &co, "copolymer_melt");
    cast(&mut s, &[("copolymer_melt", 250)], "shell_copolymer", 4);

    assemble(&mut s, &[("film_polyethylene", 1)], "part_seal_ring");
    s.add("tank_t1", 1);
    let tank = [("tank_t1", 1), ("pipe_polyethylene", 4)];
    assemble(&mut s, &tank, "tank_t2");
    s.add("chest_t2", 1);
    let chest = [("chest_t2", 1), ("shell_copolymer", 4)];
    assemble(&mut s, &chest, "chest_t3");

    s.add("film_polyethylene", 1);
    chem(&mut s, &[("film_polyethylene", 8)], "naphtha");
}

#[test]
fn prepreg_and_heat_epoxy_make_the_two_boards() {
    let mut s = Stock::default();
    s.add("epoxy_liquid", 750);
    s.add("glass_fiber", 8);
    s.add("diamine", 250);
    let prepreg = [("epoxy_liquid", 250), ("glass_fiber", 4)];
    cast(&mut s, &prepreg, "prepreg_glass", 2);
    assemble(&mut s, &[("prepreg_glass", 4)], "board_composite");
    assert_eq!(s.has("board_composite"), 1);
    s.add("epoxy_liquid", 250);
    let cure = [("epoxy_liquid", 500), ("diamine", 250)];
    chem(&mut s, &cure, "epoxy_heat_resin");
    s.add("glass_fiber_sheet", 2);
    let board = [("glass_fiber_sheet", 2), ("epoxy_heat_resin", 1)];
    assemble(&mut s, &board, "board_composite_heat");
    s.add("copper_plate", 2);
    let laminate = [("board_composite_heat", 1), ("copper_plate", 2)];
    assemble(&mut s, &laminate, "pcb_laminate");
    assert_eq!(s.has("pcb_laminate"), 12);
}

#[test]
fn rare_gases_fill_lamps_and_cold_is_recovered() {
    let mut s = Stock::default();
    s.add("nitrogen", 2000);
    s.add("oxygen", 2000);
    run(&mut s, TOWER, 3, &[("nitrogen", 1000)], "helium", 2);
    run(&mut s, TOWER, 3, &[("oxygen", 1000)], "xenon", 2);
    assert_eq!((s.has("neon"), s.has("krypton")), (80, 80));
    for (k, n) in [("wire", 4), ("glass", 6), ("iron_plate", 1)] {
        s.add(k, n);
    }
    s.add("resonance_crystal", 1);
    let krypton = [
        ("krypton", 40),
        ("wire", 2),
        ("glass", 2),
        ("iron_plate", 1),
    ];
    chem(&mut s, &krypton, "ceiling_lamp");
    chem(
        &mut s,
        &[("neon", 40), ("glass", 2), ("wire", 2)],
        "deco_star_lamp",
    );
    let xenon = [("xenon", 20), ("glass", 2), ("resonance_crystal", 1)];
    chem(&mut s, &xenon, "deco_lamp");
    s.add("pipe_t3", 8);
    s.add("part_seal_ring", 4);
    let leak = [("helium", 40), ("pipe_t3", 8), ("part_seal_ring", 4)];
    chem(&mut s, &leak, "pipe_sealed_t3");

    s.add("compressed_air", 1000);
    s.add("liquid_nitrogen", 500);
    let cold = [("compressed_air", 1000), ("liquid_nitrogen", 200)];
    chem(&mut s, &cold, "chilled_air");
    let lox = [("oxygen", 1000), ("liquid_nitrogen", 300)];
    s.add("oxygen", 1000);
    chem(&mut s, &lox, "liquid_oxygen");
    s.add("cumene", 1000);
    let ox = [("cumene", 1000), ("liquid_oxygen", 500)];
    chem(&mut s, &ox, "cumene_peroxide");
}
