//! 六档控制板和驱动件只能在六档以上的组件线上总装。

const PIECES: [&str; 2] = ["control_board_t6", "drive_t6"];

#[test]
fn tier_six_boards_and_drives_only_come_off_the_line() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    for piece in PIECES {
        let makers: Vec<_> = (recipes.all().iter())
            .filter(|r| items.get(r.output.item).key == piece)
            .collect();
        assert_eq!(makers.len(), 1, "{piece} 只该有一条做法");
        assert_eq!(makers[0].station, "component_line_controller_t6");
        assert_eq!(makers[0].ingredients().len(), 5);
    }
    let book = mw_content::station_book().unwrap();
    let poured = (book.fluids().iter()).flat_map(|r| r.items_out.iter());
    for (k, _) in poured {
        assert!(!PIECES.contains(&k.as_str()), "{k} 还能在化工表里做");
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
