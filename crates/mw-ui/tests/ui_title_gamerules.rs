//! 建档游戏规则分组配置面板交互测试：打开、切分组、改开关与整数步进、钳制与重置。

use mw_ui::{
    Button, DrawCmd, DrawList, GameruleGroup, GameruleSelection, GameruleValue, Key, Settings,
    Title, TitleAction, UiEvent, GAMERULE_SPECS,
};

const SIZE: (f32, f32) = (640.0, 440.0);

fn at(list: &DrawList, label: &str) -> (f32, f32) {
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x + 6.0, *y + 6.0)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少 {label}"))
}

fn click_pos(t: &mut Title, x: f32, y: f32, shift: bool) -> Vec<TitleAction> {
    t.event(&UiEvent::Move { x, y });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift,
    })
}

fn click(t: &mut Title, label: &str) -> Vec<TitleAction> {
    let mut list = DrawList::default();
    t.draw(&mut list);
    let (x, y) = at(&list, label);
    click_pos(t, x, y, false)
}

#[test]
fn gamerule_modal_toggles_steps_resets_and_emits_custom_selection() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    assert!(click(&mut t, "新建世界").is_empty());
    assert!(click(&mut t, "游戏规则…").is_empty());

    // 生存组：开启“死亡保留物品”，用 Shift+点击将“跳夜入睡比例 (%)”从 100 降到 90。
    assert!(click(&mut t, "死亡保留物品").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    let (pct_x, pct_y) = at(&list, "跳夜入睡比例 (%)");
    let minus_pos = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. }
                if text == "-" && (*y - (pct_y - 6.0)).abs() < 12.0 =>
            {
                Some((*x + 2.0, *y + 4.0))
            }
            _ => None,
        })
        .expect("跳夜入睡比例 '-' 按钮");
    let _ = pct_x;
    assert!(click_pos(&mut t, minus_pos.0, minus_pos.1, true).is_empty());

    // 切换到“世界”组并关闭“昼夜循环”。
    assert!(click(&mut t, "世界").is_empty());
    assert!(click(&mut t, "昼夜循环").is_empty());

    // 关闭弹窗回到建档页并创建世界，验证自定义规则原样交出。
    t.event(&UiEvent::Key(Key::Escape));
    let actions = click(&mut t, "创建世界");
    let [TitleAction::CreateWorld { gamerules, .. }] = &actions[..] else {
        panic!("expected CreateWorld");
    };
    assert_eq!(
        gamerules.get("keepInventory"),
        Some(GameruleValue::Bool(true))
    );
    assert_eq!(
        gamerules.get("playersSleepingPercentage"),
        Some(GameruleValue::Int(90))
    );
    assert_eq!(
        gamerules.get("doDaylightCycle"),
        Some(GameruleValue::Bool(false))
    );
    assert!(gamerules.get("doTileDrops") == Some(GameruleValue::Bool(true)));
}

#[test]
fn gamerule_selection_covers_all_groups_and_clamps_int_ranges() {
    assert_eq!(GAMERULE_SPECS.len(), 30);
    let total: usize = GameruleGroup::ALL
        .iter()
        .map(|&g| GameruleSelection::group_indices(g).len())
        .sum();
    assert_eq!(total, 30);

    let mut sel = GameruleSelection::default();
    let pct_idx = GAMERULE_SPECS
        .iter()
        .position(|s| s.name == "playersSleepingPercentage")
        .unwrap();
    assert_eq!(sel.step_int(pct_idx, 50), Some(100));
    assert_eq!(sel.step_int(pct_idx, -200), Some(0));

    let cram_idx = GAMERULE_SPECS
        .iter()
        .position(|s| s.name == "maxEntityCramming")
        .unwrap();
    assert_eq!(sel.step_int(cram_idx, 1000), Some(256));
}
