use super::*;

fn recipe(
    station: &str,
    fluids_in: &[(&str, u32)],
    items_in: &[(&str, u32)],
    fluids_out: &[(&str, u32)],
    items_out: &[(&str, u32)],
) -> FluidRecipe {
    let own = |l: &[(&str, u32)]| l.iter().map(|&(k, n)| (k.to_owned(), n)).collect();
    FluidRecipe {
        station: station.into(),
        fluids_in: own(fluids_in),
        items_in: own(items_in),
        fluids_out: own(fluids_out),
        items_out: own(items_out),
        ..Default::default()
    }
}

fn table() -> Vec<FluidRecipe> {
    vec![
        recipe("pump", &[], &[], &[("water", 1000)], &[]),
        recipe(
            "mixer",
            &[("water", 1000)],
            &[("sulfur", 2)],
            &[("acid", 1000)],
            &[],
        ),
        recipe(
            "chem",
            &[("acid", 500)],
            &[("concentrate", 2)],
            &[("waste", 500)],
            &[("oxide", 2)],
        ),
        recipe("caster", &[("molten", 100)], &[], &[], &[("plate", 1)]),
        recipe("melter", &[], &[("ingot", 1)], &[("molten", 100)], &[]),
    ]
}

fn inputs(l: &[(&str, u32)]) -> Vec<(String, u32)> {
    l.iter().map(|&(k, n)| (k.to_owned(), n)).collect()
}

#[test]
fn a_recipe_grows_into_a_line_from_its_source() {
    let fluids = table();
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let line = book
        .line("oxide", &inputs(&[("concentrate", 2), ("acid", 500)]), &[])
        .unwrap();
    let names: Vec<_> = line.iter().map(|s| s.machine.as_str()).collect();
    assert_eq!(names, ["pump", "mixer", "chem"]);
    // 四次浸出要 2,000 毫升酸，混合机跑两次，水泵跑两次。
    assert_eq!(runs(&line, 4), [2, 2, 4]);
}

#[test]
fn a_fluid_made_from_what_is_being_made_is_a_loop() {
    let fluids = table();
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let why = book
        .line("plate", &inputs(&[("molten", 100)]), &["ingot".into()])
        .unwrap_err();
    assert!(why.contains("绕成了圈"), "{why}");
}
