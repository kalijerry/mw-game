//! 舱段返回件和试样不能从装配机直接拿到，在轨返回件贯通跃迁门。

#[test]
fn station_outputs_are_exclusive_and_the_gate_uses_a_reference() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let id = |key: &str| items.id(key).unwrap();
    for key in [
        "orb_datum",
        "orb_voltage",
        "orb_pressure",
        "orb_blank",
        "orb_crystal",
        "orb_fiber",
        "orb_alloy",
    ] {
        assert!(recipes.makers(id(key)).is_empty(), "{key}");
    }
    let check = |out, need: &[(&str, u32)]| {
        // 返工走样件的配方要先有一次正式产出，不算另一条来路。
        let rework = items.id(&format!("{out}_rework"));
        let makers: Vec<_> = recipes
            .makers(id(out))
            .into_iter()
            .filter(|r| !r.ingredients().iter().any(|s| Some(s.item) == rework))
            .collect();
        assert_eq!(makers.len(), 1, "{out}");
        let inputs = makers[0].ingredients();
        for &(key, count) in need {
            assert!(
                inputs.iter().any(|s| s.item == id(key) && s.count == count),
                "{key}"
            );
        }
    };
    check(
        "orb_reference",
        &[
            ("orb_gauge", 1),
            ("orb_crystal", 2),
            ("orb_fiber", 4),
            ("orb_alloy", 1),
        ],
    );
    check(
        "warp_sector_control_a",
        &[("orb_reference", 1), ("control_board_t7", 2)],
    );
}
