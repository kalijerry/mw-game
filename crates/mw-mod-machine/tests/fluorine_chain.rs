//! 氟化工整链：萤石到氢氟酸、氟气、含氟衬板，以及衬板和湿法刻蚀的去处。

mod bench;

use bench::stock::{run, Stock};

/// 铀的工序耗电大，要三档控制器。
const HOT: &str = "base:chem_controller_t3";

fn chem(s: &mut Stock, inputs: &[(&str, u32)], out: &str) {
    run(s, "base:chem_controller_t2", 2, inputs, out, 1);
}

#[test]
fn fluorite_ends_as_lining_that_seals_and_lines_tanks() {
    let mut s = Stock::default();
    s.add("ore_fluorite", 4);
    s.add("sulfuric_acid", 1000);
    let dissolve = [("ore_fluorite", 4), ("sulfuric_acid", 1000)];
    chem(&mut s, &dissolve, "hydrofluoric_acid");
    assert_eq!(s.has("gypsum"), 4);
    chem(&mut s, &[("hydrofluoric_acid", 1000)], "fluorine");
    s.add("ethylene", 500);
    s.add("fluorine", 500);
    let tfe = [("ethylene", 500), ("fluorine", 1000)];
    chem(&mut s, &tfe, "tetrafluoroethylene");
    chem(&mut s, &[("tetrafluoroethylene", 1000)], "ptfe_melt");
    let melt = [("ptfe_melt", 250)];
    run(&mut s, "base:caster_t2", 2, &melt, "sheet_ptfe", 4);
    assert_eq!(s.has("sheet_ptfe"), 4);
    s.add("sand", 1);
    s.add("cobble", 1);
    let concrete = [("gypsum", 2), ("sand", 1), ("cobble", 1)];
    run(&mut s, "base:assembler_t3", 3, &concrete, "concrete", 1);
}

#[test]
fn yellowcake_is_fluorinated_enriched_and_gives_acid_back() {
    let mut s = Stock::default();
    s.add("yellowcake", 4);
    s.add("hydrofluoric_acid", 400);
    s.add("fluorine", 200);
    let acid = [("yellowcake", 4), ("hydrofluoric_acid", 400)];
    run(&mut s, HOT, 3, &acid, "uranium_tetrafluoride", 1);
    let salt = [("uranium_tetrafluoride", 4), ("fluorine", 200)];
    run(&mut s, HOT, 3, &salt, "uranium_hexafluoride", 1);
    let gas = [("uranium_hexafluoride", 400)];
    let out = "enriched_uranium_hexafluoride";
    run(&mut s, "base:centrifuge_t3", 3, &gas, out, 1);
    assert_eq!(s.has(out), 100);
    assert_eq!(s.has("depleted_uranium"), 3);
    s.add("hydrogen", 200);
    let burn = [(out, 100), ("hydrogen", 200)];
    let kiln = "base:foundry_controller_t3";
    run(&mut s, kiln, 3, &burn, "uranium_pellet", 1);
    assert_eq!(s.has("hydrofluoric_acid"), 300);
}
