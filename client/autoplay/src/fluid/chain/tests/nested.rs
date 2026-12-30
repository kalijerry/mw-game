//! 支线末级再接一条进料线时，核对祖先产品、输出罐与产次。

use super::*;

#[test]
fn a_secondary_feed_uses_its_parent_run_count_and_avoids_a_cycle() {
    let fluids = vec![
        recipe("air_pump", &[], &[], &[("air", 1000)], &[]),
        recipe(
            "separator",
            &[],
            &[],
            &[("fuel", 500), ("gas", 500)],
            &[],
        ),
        recipe("water_pump", &[], &[], &[("water", 500)], &[]),
        recipe(
            "recycle",
            &[],
            &[("component", 1)],
            &[("wash", 1000)],
            &[],
        ),
        recipe("washer", &[("water", 500)], &[], &[("wash", 500)], &[]),
        recipe(
            "mixer",
            &[("gas", 600), ("wash", 750)],
            &[],
            &[("binder", 1000)],
            &[],
        ),
        recipe(
            "press",
            &[("air", 500), ("binder", 600)],
            &[],
            &[],
            &[("component", 1)],
        ),
    ];
    let machine = |r: &FluidRecipe| r.station.clone();
    let cost = |_: &str| 1.0;
    let book = Catalog {
        fluids: &fluids,
        machine: &machine,
        cost: &cost,
    };
    let plan = book
        .plan("component", &inputs(&[("air", 500), ("binder", 600)]), &[])
        .unwrap();
    let [side] = plan.sides.as_slice() else {
        panic!("主线应有一条支线");
    };
    let child = side.nested.as_ref().expect("混合机应有自己的支线");
    let main = runs(&plan.main, 3);
    let parent = side.runs(main[side.join]);
    assert_eq!(parent, [3, 2]);
    assert_eq!(side.stages[0].feed, 2);
    assert_eq!(child.runs(parent[child.join]), [3, 3]);
    let order: Vec<_> = plan.side_stages().map(|s| s.machine.as_str()).collect();
    assert_eq!(order, ["water_pump", "washer", "separator", "mixer"]);
}
