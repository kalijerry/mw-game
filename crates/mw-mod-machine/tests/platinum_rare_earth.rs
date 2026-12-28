//! 铂族分离与稀土磁钢从原料走到成品：每一步放下机器、接电、投料灌液，上一步的产物喂给下一步。
//! 期望件数按规则推导（数值暂定）：阳极泥 4 份脱铜得渣 2，渣 4 份出铂粉 2、钯粉 2、难溶渣 2，
//! 难溶渣 2 份出锇、钌各 1 和铑铱渣 2，铑铱渣 2 份出铑、铱各 1。
//! 重砂 4 份得精矿 2；精矿 4 份分出轻组 2、重组 1；轻组 4 份得钕、铈氧化物各 2；
//! 重组 2 份得镝、钇氧化物各 1；钕 4、镝 1、铁锭 8 烧成毛坯 8。

mod kit;
use kit::place;
use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::BlockPos;

fn item(shop: &Workshop, key: &str) -> u32 {
    shop.items().id(key).unwrap_or_else(|| panic!("缺 {key}")).0
}

fn fill(shop: &Workshop, spot: BlockPos, fluid: &str, ml: u32) {
    let id = shop.fluid_id(fluid).unwrap();
    shop.read_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(id, ml).unwrap();
    })
    .unwrap();
}

/// 跑一批，核对出料口里各物品的件数。
fn step(device: &str, put: &[(&str, u32)], fluid: Option<(&str, u32)>, want: &[(&str, u32)]) {
    let (mut shop, spot) = place(device);
    if let Some((f, ml)) = fluid {
        fill(&shop, spot, f, ml);
    }
    for (k, n) in put {
        let id = item(&shop, k);
        shop.with_machine(spot, |m| ItemIo::insert(m, id, *n))
            .unwrap();
    }
    if shop.must_pick_at(spot) {
        let (first, out) = (item(&shop, put[0].0), item(&shop, want[0].0));
        let wanted = shop.recipes_at(spot).into_iter().find(|r| {
            r.inputs.iter().any(|&(i, _)| i == first) && r.outputs.iter().any(|&(i, _)| i == out)
        });
        shop.set_recipe_choice(spot, Some(wanted.unwrap().id))
            .unwrap();
    }
    shop.advance(17_000).unwrap();
    for (k, n) in want {
        let id = item(&shop, k);
        let got = shop.read_machine(spot, |m| m.output.count(id)).unwrap();
        assert_eq!(got, *n, "{device} 出 {k}");
    }
}

#[test]
fn copper_refining_slime_ends_in_six_platinum_group_metals() {
    step(
        "base:electrolyzer_t3",
        &[("copper_ingot", 8)],
        Some(("water", 1000)),
        &[("anode_slime", 1), ("copper_cathode", 7)],
    );
    step(
        "base:chem_controller_t3",
        &[("anode_slime", 4)],
        Some(("sulfuric_acid", 500)),
        &[("slime_residue", 2), ("powder_silver", 1)],
    );
    step(
        "base:chem_controller_t3",
        &[("slime_residue", 4)],
        Some(("hydrochloric_acid", 500)),
        &[
            ("powder_platinum", 2),
            ("powder_palladium", 2),
            ("pgm_insoluble", 2),
        ],
    );
    step(
        "base:chem_controller_t3",
        &[("pgm_insoluble", 2)],
        Some(("nitric_acid", 500)),
        &[
            ("powder_osmium", 1),
            ("powder_ruthenium", 1),
            ("rhodium_iridium_residue", 2),
        ],
    );
    step(
        "base:chem_controller_t3",
        &[("rhodium_iridium_residue", 2)],
        Some(("hydrochloric_acid", 500)),
        &[("powder_rhodium", 1), ("powder_iridium", 1)],
    );
    step(
        "base:furnace_t2",
        &[("powder_platinum", 1)],
        None,
        &[("ingot_platinum", 1)],
    );
}

#[test]
fn heavy_sand_ends_in_rare_earth_magnets() {
    step(
        "base:chem_controller_t3",
        &[("heavy_sand", 4)],
        Some(("sulfuric_acid", 1000)),
        &[("rare_earth_concentrate", 2)],
    );
    step(
        "base:centrifuge_t2",
        &[("rare_earth_concentrate", 4)],
        Some(("solvent", 1000)),
        &[("light_earth_mix", 2), ("heavy_earth_mix", 1)],
    );
    step(
        "base:centrifuge_t2",
        &[("light_earth_mix", 4)],
        Some(("solvent", 1000)),
        &[("oxide_neodymium", 2), ("oxide_cerium", 2)],
    );
    step(
        "base:centrifuge_t2",
        &[("heavy_earth_mix", 2)],
        Some(("solvent", 1000)),
        &[("oxide_dysprosium", 1), ("oxide_yttrium", 1)],
    );
    step(
        "base:electrolyzer_t3",
        &[
            ("oxide_neodymium", 4),
            ("oxide_dysprosium", 1),
            ("iron_ingot", 8),
        ],
        None,
        &[("magnet_blank", 8)],
    );
    step(
        "base:assembler_t2",
        &[("magnet_blank", 1), ("wire", 2)],
        None,
        &[("magnet_rare_earth", 1)],
    );
}

#[test]
fn spent_catalyst_returns_part_of_its_platinum() {
    step(
        "base:chem_controller_t3",
        &[("pt_catalyst", 1)],
        Some(("naphtha", 1000)),
        &[("spent_pt_catalyst", 1)],
    );
    step(
        "base:chem_controller_t3",
        &[("spent_pt_catalyst", 8)],
        Some(("hydrochloric_acid", 500)),
        &[("powder_platinum", 1)],
    );
}

#[test]
fn fine_fractions_feed_oriented_and_samarium_magnets() {
    step(
        "base:chem_controller_t3",
        &[("light_earth_mix", 8)],
        Some(("solvent", 2000)),
        &[
            ("oxide_neodymium", 4),
            ("oxide_cerium", 2),
            ("oxide_praseodymium", 1),
            ("oxide_samarium", 1),
        ],
    );
    step(
        "base:press_t2",
        &[("magnet_blank", 4), ("oxide_praseodymium", 1)],
        None,
        &[("oriented_compact", 6)],
    );
    step(
        "base:assembler_t2",
        &[("oriented_compact", 1)],
        None,
        &[("magnet_rare_earth", 1)],
    );
    step(
        "base:assembler_t2",
        &[("oxide_samarium", 1), ("iron_dust", 2)],
        None,
        &[("magnet_samarium", 1)],
    );
    step(
        "base:assembler_t2",
        &[("magnet_samarium", 2), ("iron_rod", 2)],
        None,
        &[("magnetic_bearing", 1)],
    );
}

/// 溶剂回收率随蒸馏塔档位升高。四、五档塔没有同档测试电源，只跑二、三档。
#[test]
fn taller_towers_recover_more_solvent() {
    for (tier, ml) in [(2, 600), (3, 700)] {
        let (mut shop, spot) = place(&format!("base:tower_controller_t{tier}"));
        fill(&shop, spot, "waste_solvent", 1000);
        if shop.must_pick_at(spot) {
            let solvent = shop.fluid_id("solvent").unwrap();
            let wanted = shop
                .recipes_at(spot)
                .into_iter()
                .find(|r| r.fluids.outputs.first().is_some_and(|o| o.0 == solvent));
            shop.set_recipe_choice(spot, Some(wanted.unwrap().id))
                .unwrap();
        }
        shop.advance(9_000).unwrap();
        let got = shop
            .read_machine(spot, |m| m.tanks_out[0].read().unwrap().contents())
            .unwrap()
            .map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a));
        assert_eq!(got, Some(("solvent".into(), ml)), "t{tier}");
    }
}
