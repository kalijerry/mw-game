//! 光模块线：从石英、铂和银做到光模块，废件能回收，调度控制器用得上。

#[test]
fn optical_modules_are_reachable() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    // 五档控制板的芯片来自硅片厂，这里直接给出。
    let raw = mw_content::survival::RAW
        .split_whitespace()
        .chain(["control_board_t5"]);
    let all = mw_content::survival::reachable_from(&items, &recipes, raw, |_| true).unwrap();
    for k in [
        "fiber_preform",
        "optical_fiber",
        "waveguide_blank",
        "waveguide_chip",
        "laser_source",
        "optical_module",
    ] {
        assert!(all.contains(k), "{k} 做不出来");
    }
    let rule = mw_content::precision::GRADED
        .iter()
        .find(|g| g.product == "optical_module")
        .expect("光模块登记了良率");
    assert_eq!((rule.full_tier, rule.scrap), (6, "optical_scrap"));
}
