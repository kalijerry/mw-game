use mw_items::{Catalog, Category, PlayerInv};
use mw_ui::{Button, Data, Screen, Settings, Ui, UiEvent};

mod common;
use common::{goto, press, SIZE};

fn egg_world() -> (mw_items::ItemRegistry, mw_items::RecipeRegistry) {
    let mut cat = Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(
        r#"{"items":[
            {"key":"spawn_egg_fauna_boar","name":"野猪召唤卵","category":"spawn_egg","max_stack":64,"color":7163707,"aliases":["刷怪蛋","召唤卵","spawn egg","summon egg"]},
            {"key":"spawn_egg_fauna_frog","name":"青蛙召唤卵","category":"spawn_egg","max_stack":64,"color":6197066,"aliases":["刷怪蛋","召唤卵","spawn egg","summon egg"]},
            {"key":"spawn_egg_mob_wanderer","name":"僵尸召唤卵","category":"spawn_egg","max_stack":64,"color":5913637,"aliases":["刷怪蛋","召唤卵","spawn egg","summon egg"]}
        ]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    cat.build().unwrap()
}

fn screen(ui: &mut Ui) -> &mut mw_ui::creative_screen::CreativeScreen {
    let Screen::Creative(s) = &mut ui.screen else {
        panic!("没有打开创造物品栏")
    };
    s
}

#[test]
fn spawn_egg_tab_groups_eggs_and_alias_search_matches_all() {
    let (items, recipes) = egg_world();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.set_creative(true);
    ui.register_creative_tab(2, "ui.creative.tab.device", Category::Device);
    ui.register_creative_tab(usize::MAX, "ui.creative.tab.spawn_egg", Category::SpawnEgg);
    let mut inv = PlayerInv::new();
    ui.event(&UiEvent::Key(mw_ui::Key::Inventory), &data, &mut inv, None);

    // 切到“召唤卵”分类页签（背包前一项，下标 6）。
    let tab = screen(&mut ui).tab_rect(6);
    goto(&mut ui, &data, &mut inv, tab);
    press(&mut ui, &data, &mut inv, Button::Left, false);
    let shown = screen(&mut ui).shown().to_vec();
    assert_eq!(shown.len(), 3);
    assert!(shown
        .iter()
        .all(|&id| items.get(id).category == Category::SpawnEgg));

    // 通过别名“刷怪蛋”搜索，命中全部三枚召唤卵。
    let search = screen(&mut ui).search_box();
    goto(&mut ui, &data, &mut inv, search);
    press(&mut ui, &data, &mut inv, Button::Left, false);
    for ch in "刷怪蛋".chars() {
        ui.event(&UiEvent::Char(ch), &data, &mut inv, None);
    }
    assert_eq!(screen(&mut ui).shown().len(), 3);

    // 清空后用拼音别名搜索。
    ui.event(&UiEvent::Key(mw_ui::Key::Escape), &data, &mut inv, None);
    for ch in "shuaguaidan".chars() {
        ui.event(&UiEvent::Char(ch), &data, &mut inv, None);
    }
    assert_eq!(screen(&mut ui).shown().len(), 3);

    // 清空后用具体生物名搜索，仅命中野猪召唤卵。
    ui.event(&UiEvent::Key(mw_ui::Key::Escape), &data, &mut inv, None);
    for ch in "野猪召唤卵".chars() {
        ui.event(&UiEvent::Char(ch), &data, &mut inv, None);
    }
    let names: Vec<_> = screen(&mut ui)
        .shown()
        .iter()
        .map(|&id| items.get(id).key.as_str())
        .collect();
    assert_eq!(names, vec!["spawn_egg_fauna_boar"]);
}
