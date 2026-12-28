//! 水热长红晶（#5436 第四段）：不靠野外采也能从矿物原料长出红晶。

#[test]
fn red_crystal_grows_without_being_gathered() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let reach = |banned: &str| {
        let raw = mw_content::survival::RAW
            .split_whitespace()
            .filter(|k| *k != "specialty_red_crystal")
            // 六档控制板要靠厂房工序，本包看不到；整机能不能造由客户端的来源测试核对。
            .chain(["hydro_autoclave_t6"]);
        mw_content::survival::reachable_from(&items, &recipes, raw, |s| s != banned).unwrap()
    };
    assert!(reach("").contains("specialty_red_crystal"));
    for station in ["hydro_autoclave", "surface_grinder", "annealing_furnace"] {
        let left = reach(station);
        assert!(
            !left.contains("specialty_red_crystal"),
            "不用 {station} 也出红晶"
        );
    }
}
