//! 堆芯材料整链：重砂到锆包壳和铪，硼砂到碳化硼。

mod bench;

use bench::stock::{run, Stock};

const CHEM: &str = "base:chem_controller_t3";
const KILN: &str = "base:foundry_controller_t3";

#[test]
fn heavy_sand_ends_as_cladding_and_hafnium() {
    let mut s = Stock::default();
    s.add("heavy_sand", 8);
    s.add("water", 500);
    s.add("coke", 2);
    s.add("chlorine", 1000);
    s.add("magnesium", 3);
    let wash = [("heavy_sand", 8), ("water", 500)];
    run(&mut s, CHEM, 3, &wash, "zircon_sand", 1);
    let chlorinate = [("zircon_sand", 2), ("coke", 2), ("chlorine", 1000)];
    run(&mut s, CHEM, 3, &chlorinate, "zirconium_feed", 1);
    let feed = [("zirconium_feed", 1000)];
    run(
        &mut s,
        "base:tower_controller_t3",
        3,
        &feed,
        "zirconium_liquor",
        1,
    );
    let zr = [("magnesium", 2), ("zirconium_liquor", 900)];
    run(&mut s, KILN, 3, &zr, "sponge_zirconium", 1);
    s.add("hafnium_liquor", 100);
    let hf = [("magnesium", 1), ("hafnium_liquor", 200)];
    run(&mut s, KILN, 3, &hf, "hafnium_ingot", 1);
    assert_eq!(s.has("hafnium_ingot"), 1);
    assert_eq!(s.has("magnesium_chloride"), 3);
    // 装配机那两步按合成表核对：海绵锆成管，管进燃料棒。
    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let takes = |out: &str, part: &str| {
        let makers = recipes.makers(items.id(out).unwrap());
        let part = items.id(part).unwrap();
        makers
            .iter()
            .any(|r| r.ingredients().iter().any(|i| i.item == part))
    };
    assert!(takes("zircaloy_tube", "sponge_zirconium"));
    assert!(takes("fission_fuel_rod_zr", "zircaloy_tube"));
    assert!(takes("fission_control_hafnium", "hafnium_ingot"));
    assert!(takes("fission_graphite", "nuclear_graphite"));
    assert!(takes("fission_control_boron", "boron_carbide"));
    assert!(takes("fission_shield", "boron_carbide"));
}

#[test]
fn brine_and_coke_end_as_boron_carbide_and_graphite() {
    let mut s = Stock::default();
    s.add("brine", 16000);
    s.add("coke", 18);
    let brine = [("brine", 4000)];
    run(&mut s, "base:caster_t2", 2, &brine, "borax", 4);
    let fire = [("borax", 4), ("coke", 2)];
    run(&mut s, KILN, 3, &fire, "boron_carbide", 1);
    run(&mut s, KILN, 3, &[("coke", 16)], "nuclear_graphite", 1);
    assert_eq!(s.has("boron_carbide"), 2);
    assert_eq!(s.has("nuclear_graphite"), 2);
}
