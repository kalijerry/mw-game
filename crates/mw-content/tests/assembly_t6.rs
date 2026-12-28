//! 六档控制板只能在组件线上总装；机壳、驱动件、执行件只在六档组件线上恒温总装。

const PIECES: [&str; 1] = ["control_board_t6"];
const FITTED: [&str; 3] = ["casing_t6", "drive_t6", "actuator_t6"];

#[test]
fn tier_six_boards_and_drives_only_come_off_the_line() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    for piece in PIECES {
        let makers: Vec<_> = (recipes.all().iter())
            .filter(|r| items.get(r.output.item).key == piece)
            .collect();
        // 驱动件另有一条用优级五档件的总装，省电，仍在同一条线上。
        let ways = if piece == "drive_t6" { 2 } else { 1 };
        assert_eq!(makers.len(), ways, "{piece} 的做法数");
        for maker in makers {
            assert_eq!(maker.station, "component_line_controller_t6");
            assert_eq!(maker.ingredients().len(), 5);
        }
    }
    let book = mw_content::station_book().unwrap();
    let poured = (book.fluids().iter()).flat_map(|r| r.items_out.iter());
    for (k, _) in poured {
        assert!(!PIECES.contains(&k.as_str()), "{k} 还能在化工表里做");
    }
}

#[test]
fn fitted_parts_need_a_steady_room_on_the_line() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let book = mw_content::station_book().unwrap();
    for piece in FITTED {
        let id = items.id(piece).unwrap();
        assert!(recipes.makers(id).is_empty(), "{piece} 不该再有物品配方");
        let makers: Vec<_> = (book.fluids().iter())
            .filter(|r| r.items_out.iter().any(|(k, _)| k == piece))
            .collect();
        // 执行件另有一条研究后省料的做法，同样要恒温。
        let ways = if piece == "actuator_t6" { 2 } else { 1 };
        assert_eq!(makers.len(), ways, "{piece} 的做法数");
        for maker in makers {
            assert_eq!(maker.station, "component_line_controller_t6");
        }
    }
}

#[test]
fn the_line_is_buildable_and_without_it_there_is_no_board() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    // 五档控制板要成品芯片，芯片由厂房工序出，这里当外部供料。
    let reach = |line: bool| {
        let raw = (mw_content::survival::RAW.split_whitespace())
            .chain([mw_content::survival::PLANT_CHIPS]);
        mw_content::survival::reachable_from(&items, &recipes, raw, |s| {
            line || !s.starts_with("component_line_controller_t6")
        })
        .unwrap()
    };
    let (with, without) = (reach(true), reach(false));
    for piece in PIECES {
        assert!(with.contains(piece), "{piece} 从矿石做不出来");
        assert!(!without.contains(piece), "没有组件线也做得出 {piece}");
    }
}

#[test]
fn every_way_to_an_actuator_needs_a_steady_room() {
    let topic: serde_json::Value =
        serde_json::from_str(include_str!("../data/topics/refractory.json")).unwrap();
    let ways: Vec<_> = (topic["fluid_recipes"].as_array().unwrap().iter())
        .filter(|r| r["item_outputs"][0][0] == "actuator_t6")
        .collect();
    assert_eq!(ways.len(), 2);
    assert!(ways.iter().all(|r| r["steady"] == true), "{ways:?}");
}
