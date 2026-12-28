//! 超越时代的树脂要能持续造：化工合成只吃流体，不靠手工刮树。

#[test]
fn resin_can_be_made_from_fluids_alone() {
    let rows: serde_json::Value =
        serde_json::from_str(include_str!("../data/residue_chem.json")).unwrap();
    let synth = rows["fluid_recipes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "synth_resin")
        .unwrap();
    assert!(synth["items"].is_null(), "树脂合成不该吃固体料");
    assert_eq!(synth["item_outputs"][0][0], "resin");
}
