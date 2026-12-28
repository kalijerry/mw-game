use super::*;
use mw_play::default_items;

fn act(key: &str) -> SiteAction {
    SiteAction {
        key: key.to_owned().into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 装取按钮归成格子，当前项高亮，没归类的按钮和行都不丢。
#[test]
fn transfers_become_cells_and_nothing_is_dropped() {
    let (items, _) = default_items().unwrap();
    let key = |k: &str| SiteValue::Key(k.to_owned().into());
    let words = |v: &str| SiteValue::Text(v.into());
    let page = SitePage {
        kind: "quantum_cabinet".into(),
        rows: vec![
            ("endgame_state".into(), key("running")),
            ("q_next".into(), key("q_ratio")),
            ("q_heat".into(), words("500 / 400")),
            ("q_demand".into(), words("1800")),
        ],
        actions: Vec::new(),
    };
    let rows: Vec<String> = [
        "状态：运行",
        "下一道：材料配比",
        "热：500 / 400",
        "耗电：1800",
    ]
    .map(str::to_owned)
    .into();
    let actions = [
        act("quantum_task:1"),
        act("put:problem_tape:1"),
        act("draw:problem_tape:3"),
        act("something_else"),
    ];
    let actions: Vec<_> = actions.into_iter().collect();
    let v = build(&page, &rows, &[], &actions, &items, &|_| 2);
    assert_eq!(v.cells.len(), 1);
    assert_eq!((v.cells[0].count, v.cells[0].have), (3, 2));
    assert_eq!((v.cells[0].put, v.cells[0].take), (Some(1), Some(2)));
    let task = &v.choices[0].options;
    assert!(task[0].selected && task[1].action == Some(0) && task[2].action.is_none());
    assert_eq!(v.meters[0].tone, Tone::Blocked);
    assert_eq!(v.readouts, [("耗电".to_owned(), "1800".to_owned())]);
    assert_eq!(v.extras, [3]);
}

/// 加减按钮排成一行：当前值居中，归零写“关”，不落到整行按钮里。
#[test]
fn number_steps_form_one_row_around_the_current_value() {
    let (items, _) = default_items().unwrap();
    let page = SitePage {
        kind: "dock".into(),
        rows: vec![
            ("dock_state".into(), SiteValue::Key("running".into())),
            ("dock_route".into(), SiteValue::Text("5".into())),
        ],
        actions: Vec::new(),
    };
    let rows: Vec<String> = ["状态：运行", "航线号：5"].map(str::to_owned).into();
    let actions: Vec<_> = ["lane:4", "lane:6", "lane:15", "lane:0"].map(act).into();
    let v = build(&page, &rows, &[], &actions, &items, &|_| 0);
    let row = &v.choices[0].options;
    let got: Vec<_> = row.iter().map(|o| (o.action, o.selected)).collect();
    let want = [
        (Some(3), false),
        (Some(0), false),
        (None, true),
        (Some(1), false),
        (Some(2), false),
    ];
    assert_eq!(got, want);
    assert_eq!((&*row[1].label, &*row[2].label), ("-1", "5"));
    assert!(v.extras.is_empty() && v.readouts.is_empty());
}

/// 没有状态行的页面：件数从页面行进格子，两种存入件数都在，缝制按钮按衣物分行。
#[test]
fn sewing_shows_stored_counts_and_one_row_per_garment() {
    let (items, _) = default_items().unwrap();
    let words = |v: &str| SiteValue::Text(v.into());
    let page = SitePage {
        kind: "sewing".into(),
        rows: vec![("cloth".into(), words("6"))],
        actions: Vec::new(),
    };
    let actions = [act("put:cloth:4"), act("put:cloth:8"), act("sew_hood_t2")];
    let rows = ["布：6".to_owned()];
    let v = build(&page, &rows, &[], &actions, &items, &|_| 9);
    assert_eq!(v.status, (String::new(), String::new()));
    assert_eq!((v.cells.len(), v.cells[0].count), (1, 6));
    assert_eq!((v.cells[0].put, v.cells[0].take), (Some(0), Some(1)));
    assert_eq!(v.choices.len(), 3);
    assert_eq!(v.choices[1].options[1].action, Some(2));
    assert!(v.readouts.is_empty() && v.extras.is_empty());
}

#[test]
fn control_room_loops_become_on_off_rows_and_overflow_goes_to_readouts() {
    let rows: Vec<_> = (0..8)
        .map(|i| {
            let value = format!("kiln.steady.{}", u8::from(i != 1));
            ("cr_loop".into(), SiteValue::Text(value))
        })
        .collect();
    let page = SitePage {
        kind: "control_room".into(),
        rows,
        actions: vec![act("control_room_stop")],
    };
    let text: Vec<String> = page.rows.iter().map(|r| r.0.to_string()).collect();
    let (items, _) = default_items().unwrap();
    let view = build(&page, &text, &[], &page.actions, &items, &|_| 0);
    assert_eq!(view.choices.len(), 6);
    assert!(view.choices[0].options[0].selected);
    assert!(view.choices[1].options[1].selected);
    assert_eq!(view.readouts.len(), 2);
    assert_eq!(view.extras, [0], "开停车按钮留在主页");
}

/// 灶台：料仓件数进格子，没有放入按钮的也画；做菜、换菜单排成行；苗床四格一排。
#[test]
fn kitchen_and_garden_get_their_own_rows() {
    let (items, _) = default_items().unwrap();
    let words = |v: &str| SiteValue::Text(v.into());
    let page = SitePage {
        kind: "kitchen".into(),
        rows: vec![("pantry:bread".into(), words("4"))],
        actions: Vec::new(),
    };
    let actions = [act("kitchen_kind"), act("cook:bread"), act("kitchen_empty")];
    let v = build(&page, &["料仓".to_owned()], &[], &actions, &items, &|_| 0);
    assert_eq!((v.cells[0].count, v.cells[0].put), (4, None));
    let picked: Vec<_> = v.choices.iter().map(|c| c.options[0].action).collect();
    assert_eq!(picked, [Some(0), Some(1)]);
    assert_eq!(v.extras, [2]);

    let page = SitePage {
        kind: "garden".into(),
        rows: vec![
            ("garden_selected".into(), words("2")),
            ("garden_open".into(), words("1 / 0")),
            ("garden_safe".into(), words("2 / 40")),
        ],
        actions: Vec::new(),
    };
    let rows = ["当前格：2", "开放：1 / 0", "已隔离：2 / 40"].map(str::to_owned);
    let v = build(&page, &rows, &[], &[act("garden_next")], &items, &|_| 0);
    let beds = &v.choices[0].options;
    assert_eq!(beds.len(), 2);
    assert!(beds[1].selected && !beds[0].selected);
    assert_eq!((v.extras.as_slice(), v.readouts.len()), (&[0][..], 3));
}

/// 仓库：存货成格子、下面是发货按钮，进出的货进读数页；工程单每样料一条量条。
#[test]
fn warehouse_stock_becomes_cells_and_orders_become_meters() {
    let (items, _) = default_items().unwrap();
    let words = |v: &str| SiteValue::Text(v.into());
    let goods = |v: &str| SiteValue::Item(v.into());
    let page = SitePage {
        kind: "bay".into(),
        rows: vec![
            ("bay_state".into(), SiteValue::Key("running".into())),
            ("bay_stored".into(), goods("bread")),
            ("bay_count".into(), words("9")),
            ("bay_inbound".into(), goods("salt")),
            ("bay_count".into(), words("2")),
        ],
        actions: Vec::new(),
    };
    let rows: Vec<String> = (0..5).map(|i| format!("行{i}：值")).collect();
    let actions = [act("bay:bread"), act("bay:")];
    let v = build(&page, &rows, &[], &actions, &items, &|_| 0);
    assert_eq!((v.cells[0].count, v.cells[0].take), (9, Some(0)));
    assert_eq!((v.readouts.len(), v.extras.as_slice()), (1, &[1][..]));

    let page = SitePage {
        kind: "exp_depot".into(),
        rows: vec![("exp_need_bread".into(), words("1 / 4"))],
        actions: Vec::new(),
    };
    let rows = ["面包：1 / 4".to_owned()];
    let actions = [act("put:bread:1"), act("put:bread:3")];
    let v = build(&page, &rows, &[], &actions, &items, &|_| 5);
    assert_eq!(v.meters[0].tone, Tone::Blocked);
    assert_eq!((v.cells[0].put, v.cells[0].take), (Some(0), Some(1)));
    assert!(v.readouts.is_empty() && v.extras.is_empty());
}

#[test]
fn hall_goods_become_cells_and_shortfalls_become_meters() {
    let items = mw_items::ItemRegistry::default();
    let page = SitePage {
        kind: "plant".into(),
        rows: vec![
            ("plant_state".into(), SiteValue::Key("running".into())),
            ("plant_clean".into(), SiteValue::Text("85% / 90%".into())),
            ("plant_demand".into(), SiteValue::Text("120".into())),
        ],
        actions: Vec::new(),
    };
    let rows: Vec<String> = ["状态：运行", "洁净度：85% / 90%", "用电：120"]
        .map(Into::into)
        .into();
    let view = build(&page, &rows, &[], &page.actions, &items, &|_| 0);
    assert_eq!(view.meters.len(), 1);
    assert_eq!(view.meters[0].tone, Tone::Blocked);
    assert_eq!(view.readouts, vec![("用电".into(), "120".into())]);
    assert!(view.notes.is_empty());
}

/// 合同台的分项画成量条，条款留在主页，没有一行丢掉。
#[test]
fn contract_lots_become_meters() {
    let (items, _) = default_items().unwrap();
    let words = |v: &str| SiteValue::Text(v.into());
    let page = SitePage {
        kind: "contract".into(),
        rows: vec![
            ("contract_state".into(), words("running")),
            ("contract_need:iron_ingot".into(), words("4 / 16 (+2)")),
            ("contract_pay:iron_ingot".into(), words("8")),
        ],
        actions: Vec::new(),
    };
    let rows: Vec<String> = ["状态：运行", "铁锭：4 / 16 (+2)", "本期货款 铁锭：8"]
        .map(str::to_owned)
        .into();
    let v = build(&page, &rows, &[], &[], &items, &|_| 0);
    assert_eq!(v.meters.len(), 1);
    assert_eq!(v.meters[0].ratio, 0.25);
    assert_eq!(v.notes.len(), 1);
    assert!(v.readouts.is_empty());
}
