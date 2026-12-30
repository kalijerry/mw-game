use super::*;

mod nested;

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
        .plan("oxide", &inputs(&[("concentrate", 2), ("acid", 500)]), &[])
        .unwrap()
        .main;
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
        .plan("plate", &inputs(&[("molten", 100)]), &["ingot".into()])
        .unwrap_err();
    assert!(why.contains("绕成了圈"), "{why}");
}

#[test]
fn a_second_fluid_gets_its_own_branch() {
    let mut fluids = table();
    fluids.push(recipe(
        "caster",
        &[("molten", 800), ("argon", 100)],
        &[],
        &[],
        &[("plate", 10)],
    ));
    fluids.push(recipe("separator", &[], &[], &[("argon", 250)], &[]));
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let plan = book
        .plan("plate", &inputs(&[("molten", 800), ("argon", 100)]), &[])
        .unwrap();
    let [beside] = plan.sides.as_slice() else {
        panic!("应当只有一条支线");
    };
    let side: Vec<_> = beside.stages.iter().map(|s| s.machine.as_str()).collect();
    assert_eq!((plan.main.len(), side), (2, vec!["separator"]));
    // 三次浇铸要 300 毫升氩，分离机每次出 250，要跑两次。
    assert_eq!(side_lots(&beside.stages, beside.ml, 3), 2);
}

#[test]
fn a_direct_source_beats_a_cheap_last_machine_with_a_long_tail() {
    let mut fluids = table();
    fluids.push(recipe("separator", &[], &[], &[("gas", 100)], &[]));
    fluids.push(recipe("compressor", &[], &[], &[("air", 100)], &[]));
    fluids.push(recipe(
        "cooler",
        &[("air", 100)],
        &[],
        &[("cold", 100)],
        &[],
    ));
    fluids.push(recipe("tower", &[("cold", 100)], &[], &[("gas", 100)], &[]));
    fluids.push(recipe("oven", &[("gas", 100)], &[], &[], &[("chip", 1)]));
    let machine = |r: &FluidRecipe| r.station.clone();
    // 末级的塔最便宜，但它前面还挂着两台。
    let cost = |k: &str| match k {
        "separator" | "compressor" => 3.0,
        _ => 1.0,
    };
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let line = book
        .plan("chip", &inputs(&[("gas", 100)]), &[])
        .unwrap()
        .main;
    let names: Vec<_> = line.iter().map(|s| s.machine.as_str()).collect();
    assert_eq!(names, ["separator", "oven"]);
}

/// 炼钢的样子：中间一级进铁水和氧气，氧气出在分离机的第二个罐。
#[test]
fn a_middle_stage_takes_a_branch_from_a_second_tank() {
    let fluids = vec![
        recipe("furnace", &[], &[("ore", 6)], &[("iron", 500)], &[]),
        recipe(
            "separator",
            &[],
            &[],
            &[("nitrogen", 800), ("oxygen", 200)],
            &[],
        ),
        recipe(
            "converter",
            &[("iron", 500), ("oxygen", 200)],
            &[],
            &[("steel", 500)],
            &[],
        ),
        recipe("mould", &[("steel", 500)], &[], &[], &[("ingot", 5)]),
    ];
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let plan = book.plan("ingot", &inputs(&[("steel", 500)]), &[]).unwrap();
    let names = |l: &[Stage]| l.iter().map(|s| s.machine.clone()).collect::<Vec<_>>();
    assert_eq!(names(&plan.main), ["furnace", "converter", "mould"]);
    let [side] = plan.sides.as_slice() else {
        panic!("应当只有一条支线");
    };
    assert_eq!(names(&side.stages), ["separator"]);
    assert_eq!((side.join, side.outlet, side.ml), (1, 2, 200));
}

/// 过氧化异丙苯的样子：连着两级各进两种流体，各接各的支线。
#[test]
fn two_stages_in_a_row_each_take_a_branch() {
    let liquid = |name: &str| recipe(name, &[], &[], &[(name, 1000)], &[]);
    let fluids = vec![
        liquid("benzene"),
        liquid("propylene"),
        liquid("oxygen"),
        recipe(
            "first",
            &[("benzene", 500), ("propylene", 500)],
            &[],
            &[("cumene", 1000)],
            &[],
        ),
        recipe(
            "second",
            &[("cumene", 1000), ("oxygen", 500)],
            &[],
            &[("peroxide", 1000)],
            &[],
        ),
    ];
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let inputs = inputs(&[("cumene", 1000), ("oxygen", 500)]);
    let plan = book.plan("peroxide", &inputs, &[]).unwrap();
    assert_eq!(plan.main.len(), 3);
    let joins: Vec<_> = plan.sides.iter().map(|s| (s.join, s.ml)).collect();
    assert_eq!(joins, [(1, 500), (2, 500)]);
}

/// 电解机只取一种气时，另一种估计装不下就要接火炬。
#[test]
fn the_unused_gas_of_a_long_run_is_flared() {
    let fluids = vec![
        recipe("pump", &[], &[], &[("water", 1000)], &[]),
        recipe(
            "cell",
            &[("water", 1000)],
            &[],
            &[("hydrogen", 2000), ("oxygen", 1000)],
            &[],
        ),
        recipe("burner", &[("hydrogen", 1000)], &[], &[], &[("chip", 1)]),
        recipe("flare_t3", &[("oxygen", 1000)], &[], &[], &[]),
    ];
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let mut plan = book
        .plan("chip", &inputs(&[("hydrogen", 1000)]), &[])
        .unwrap();
    crate::fluid::vent::open(&mut plan, &[1, 1, 1], &[]);
    assert_eq!(plan.main[1].vent, None);
    crate::fluid::vent::open(&mut plan, &[4, 4, 8], &[]);
    let vents: Vec<_> = plan.main.iter().map(|s| s.vent).collect();
    assert_eq!(vents, [None, Some(2), None]);
}

/// 支线里的气在第二个罐（焦炉煤气）：那一级记下从第二个罐接。
#[test]
fn a_branch_may_draw_from_the_second_tank_between_its_own_stages() {
    let fluids = vec![
        recipe("furnace", &[], &[("ore", 1)], &[("iron", 500)], &[]),
        recipe(
            "oven",
            &[],
            &[("coal", 4)],
            &[("tar", 200), ("gas", 600)],
            &[],
        ),
        recipe("stove", &[("gas", 400)], &[], &[("blast", 1200)], &[]),
        recipe(
            "converter",
            &[("iron", 500), ("blast", 1200)],
            &[],
            &[],
            &[("steel", 1)],
        ),
    ];
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let inputs = inputs(&[("iron", 500), ("blast", 1200)]);
    let plan = book.plan("steel", &inputs, &[]).unwrap();
    let side = &plan.sides[0];
    let stages = side.stages.iter();
    let feeds: Vec<_> = stages.map(|s| (s.machine.as_str(), s.feed)).collect();
    assert_eq!(feeds, [("oven", 2), ("stove", 1)]);
    assert_eq!(side.outlet, 1);
}
