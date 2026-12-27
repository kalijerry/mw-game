//! 轻量版覆盖的配方要有机器认领它的工位。
//!
//! 写了没有机器的工位，读表能算出可达，游戏里却永远做不出来。

/// 轻量版的材料差异。
const MATERIALS: &str = include_str!("../../mw-packs/data/editions/light/recipes/materials.json");

#[test]
fn every_light_material_has_a_machine_that_runs_it() {
    let book = mw_content::station_book().unwrap();
    let file: serde_json::Value = serde_json::from_str(MATERIALS).unwrap();
    for r in file["add"].as_array().unwrap() {
        let station = r["station"].as_str().unwrap();
        let by_hand = matches!(station, "workbench" | "furnace" | "campfire" | "anvil");
        assert!(
            by_hand || book.tier(station).is_some(),
            "{} 没有机器能做",
            r["id"]
        );
    }
}
