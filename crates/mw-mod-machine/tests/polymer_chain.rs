//! 裂解、塑料、树脂、耐热膜和空分：从石脑油、水、空气和沙子一路做到成品。
//!
//! 每道工序放一台真机器、通电、只喂上游做出来的料，产物记进同一本账再喂给下一道。

use std::collections::BTreeMap;

mod bench;

use bench::{matches, powered};
use mw_machine::ItemIo;

/// 手头有的料：流体记毫升，物品记件数。
#[derive(Default)]
struct Stock(BTreeMap<String, u64>);

impl Stock {
    fn add(&mut self, key: &str, n: u64) {
        *self.0.entry(key.to_owned()).or_default() += n;
    }

    fn take(&mut self, key: &str, n: u64) {
        let have = self.0.entry(key.to_owned()).or_default();
        assert!(*have >= n, "{key} 只有 {have}，要 {n}");
        *have -= n;
    }

    fn has(&self, key: &str) -> u64 {
        self.0.get(key).copied().unwrap_or(0)
    }
}

/// 开 `times` 台 `device` 各做一批出 `key` 的配方。
fn run(stock: &mut Stock, device: &str, tier: u8, inputs: &[(&str, u32)], key: &str, times: u32) {
    for _ in 0..times {
        let (mut shop, spot) = powered(device, tier);
        let recipe = shop
            .recipes_at(spot)
            .into_iter()
            .find(|r| matches(&shop, r, inputs, key))
            .unwrap_or_else(|| panic!("{device} 没有 {inputs:?} → {key}"));
        shop.set_recipe_choice(spot, Some(recipe.id)).unwrap();
        let mut tank = 0;
        for &(k, n) in inputs {
            stock.take(k, u64::from(n));
            if let Some(f) = shop.fluid_id(k) {
                shop.with_machine(spot, |m| {
                    m.tanks_in[tank].write().unwrap().fill(f, n).unwrap();
                })
                .unwrap();
                tank += 1;
            } else {
                let id = shop.items().id(k).unwrap().0;
                shop.with_machine(spot, |m| ItemIo::insert(m, id, n))
                    .unwrap();
            }
        }
        shop.advance(120_000).unwrap();
        for &(f, _) in &recipe.fluids.outputs {
            let name = shop.fluid_key(f).unwrap().to_owned();
            let held: u32 = shop
                .read_machine(spot, |m| {
                    m.tanks_out
                        .iter()
                        .filter_map(|t| t.read().unwrap().contents())
                        .filter(|c| c.0 == f)
                        .map(|c| c.1)
                        .sum()
                })
                .unwrap();
            assert!(held > 0, "{device} 没做出 {name}");
            stock.add(&name, u64::from(held));
        }
        for &(i, n) in &recipe.outputs {
            let name = shop.items().get(mw_items::ItemId(i)).key.clone();
            let held = shop.read_machine(spot, |m| m.output.count(i)).unwrap();
            assert!(held >= n, "{device} 没做出 {name}");
            stock.add(&name, u64::from(held));
        }
    }
}

const CHEM: &str = "base:chem_controller_t2";
const CASTER: &str = "base:caster_t2";
const FOUNDRY: &str = "base:foundry_controller_t3";
const TOWER: &str = "base:tower_controller_t3";

fn chem(stock: &mut Stock, inputs: &[(&str, u32)], key: &str, times: u32) {
    run(stock, CHEM, 2, inputs, key, times);
}

/// 空气：压缩、预冷、精馏。
fn air(stock: &mut Stock) {
    run(stock, "base:air_separator_t2", 2, &[], "compressed_air", 3);
    chem(
        stock,
        &[("compressed_air", 1000), ("water", 200)],
        "chilled_air",
        12,
    );
    run(stock, TOWER, 3, &[("chilled_air", 1000)], "argon", 12);
}

/// 裂解、分离、两种塑料。
fn olefins(stock: &mut Stock) {
    chem(stock, &[("naphtha", 500), ("water", 500)], "cracked_gas", 8);
    let cold = [("cracked_gas", 1000), ("liquid_nitrogen", 100)];
    chem(stock, &cold, "cold_cracked_gas", 8);
    run(
        stock,
        TOWER,
        3,
        &[("cold_cracked_gas", 1000)],
        "ethylene",
        8,
    );
    let pe = [("ethylene", 1000), ("hydrogen", 50)];
    chem(stock, &pe, "polyethylene_melt", 1);
    let pp = [("propylene", 1000), ("hydrogen", 50)];
    chem(stock, &pp, "polypropylene_melt", 1);
    run(
        stock,
        CASTER,
        2,
        &[("polyethylene_melt", 250)],
        "sheet_polyethylene",
        4,
    );
    run(
        stock,
        CASTER,
        2,
        &[("polypropylene_melt", 250)],
        "tube_polypropylene",
        4,
    );
}

/// 芳烃、苯酚丙酮、环氧、聚碳酸酯和耐热膜。
fn resins(stock: &mut Stock) {
    let reform = [("naphtha", 1000), ("hydrogen", 100)];
    chem(stock, &reform, "reformate", 4);
    run(stock, TOWER, 3, &[("reformate", 800)], "benzene", 4);
    chem(stock, &[("benzene", 500), ("propylene", 500)], "cumene", 2);
    chem(
        stock,
        &[("cumene", 1000), ("oxygen", 500)],
        "cumene_peroxide",
        2,
    );
    run(
        stock,
        "base:tower_controller_t2",
        2,
        &[("cumene_peroxide", 1000)],
        "phenol",
        2,
    );
    chem(stock, &[("phenol", 600), ("acetone", 300)], "bisphenol", 2);
    chem(
        stock,
        &[("bisphenol", 500), ("propylene", 250)],
        "epoxy_liquid",
        1,
    );
    run(stock, CASTER, 2, &[("epoxy_liquid", 250)], "epoxy_resin", 3);
    chem(
        stock,
        &[("bisphenol", 900), ("oxygen", 300)],
        "polycarbonate_melt",
        1,
    );
    run(
        stock,
        CASTER,
        2,
        &[("polycarbonate_melt", 250)],
        "pane_polycarbonate",
        4,
    );
    chem(
        stock,
        &[("benzene", 500), ("nitrogen", 1000)],
        "aromatic_nitride",
        1,
    );
    chem(
        stock,
        &[("aromatic_nitride", 500), ("hydrogen", 600)],
        "diamine",
        1,
    );
    chem(
        stock,
        &[("xylene", 500), ("oxygen", 1000)],
        "dianhydride",
        1,
    );
    chem(
        stock,
        &[("diamine", 500), ("dianhydride", 500)],
        "polyimide_solution",
        1,
    );
    run(
        stock,
        CASTER,
        2,
        &[("polyimide_solution", 250)],
        "polyimide_film",
        4,
    );
}

#[test]
fn naphtha_water_and_air_become_plastics_resins_and_film() {
    let mut s = Stock::default();
    s.add("water", 20_000);
    s.add("naphtha", 20_000);
    s.add("glass", 1);
    s.add("copper_plate", 1);
    air(&mut s);
    olefins(&mut s);
    resins(&mut s);
    assert_eq!(s.has("polyimide_film"), 4);
    run(
        &mut s,
        "base:former_t2",
        2,
        &[("glass", 1)],
        "glass_fiber",
        1,
    );
    let sheet = [("glass_fiber", 4), ("epoxy_resin", 1)];
    run(
        &mut s,
        "base:assembler_t2",
        2,
        &sheet,
        "glass_fiber_sheet",
        1,
    );
    let laminate = [("glass_fiber_sheet", 1), ("copper_plate", 1)];
    run(&mut s, "base:assembler_t2", 2, &laminate, "pcb_laminate", 1);
    assert_eq!(s.has("pcb_laminate"), 4);
}

#[test]
fn argon_and_liquid_nitrogen_are_used() {
    let mut s = Stock::default();
    s.add("water", 20_000);
    s.add("molten_titanium", 800);
    s.add("sand", 4);
    s.add("plate_rubber", 1);
    air(&mut s);
    let ti = [("molten_titanium", 800), ("argon", 100)];
    run(&mut s, FOUNDRY, 3, &ti, "plate_titanium", 1);
    run(
        &mut s,
        FOUNDRY,
        3,
        &[("argon", 200), ("sand", 4)],
        "boule_silicon",
        1,
    );
    let grind = [("liquid_nitrogen", 100), ("plate_rubber", 1)];
    run(&mut s, FOUNDRY, 3, &grind, "powder_rubber", 1);
    assert_eq!(s.has("plate_titanium"), 10);
    assert_eq!(s.has("boule_silicon"), 2);
}

#[test]
fn light_gas_cracks_too() {
    let mut s = Stock::default();
    s.add("water", 500);
    s.add("light_gas", 500);
    chem(
        &mut s,
        &[("light_gas", 500), ("water", 500)],
        "cracked_gas",
        1,
    );
    assert_eq!(s.has("cracked_gas"), 800);
}
