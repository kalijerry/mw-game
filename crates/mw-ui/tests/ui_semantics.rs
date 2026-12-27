//! 标题页、新建世界弹窗与背包界面的语义节点树及默认零分配采集回归测试。

mod common;

use common::{stack, world};
use mw_items::PlayerInv;
use mw_ui::draw::{DrawCmd, DrawList, UiRole};
use mw_ui::{
    Button, Data, Key, PackSelection, Settings, Title, TrialGroup, Ui, UiEvent, WorldEntry,
    WorldHealthBadge,
};

fn collect_title(t: &Title) -> DrawList {
    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    t.draw(&mut list);
    list
}

#[test]
fn semantics_stay_empty_when_disabled() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut p = PlayerInv::new();
    p.inv.set(0, Some(stack(&w, "log", 4)));

    let mut t = Title::new((1280.0, 800.0), Settings::default(), true)
        .with_trials(vec![TrialGroup {
            id: "travel",
            trials: vec!["vehicles"],
        }])
        .with_available_packs(PackSelection::default());
    t.set_build_info("v0.1 · wgpu");

    let mut off = DrawList::default();
    t.draw(&mut off);
    assert!(off.hints().is_empty());

    t.event(&UiEvent::Key(Key::Enter));
    let mut off_create = DrawList::default();
    t.draw(&mut off_create);
    assert!(off_create.hints().is_empty());

    let mut ui = Ui::new((1280.0, 800.0), Settings::default());
    ui.enable_recipes();
    ui.open_inventory(false);
    let mut off_inv = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut off_inv);
    assert!(off_inv.hints().is_empty());
}

#[test]
fn title_exports_pills_badge_continue_label_and_bordered_exit() {
    let mut t = Title::new((1280.0, 800.0), Settings::default(), true)
        .with_worlds(vec![WorldEntry {
            slug: "main".into(),
            display_name: "主世界".into(),
            seed: Some(42),
            light: false,
            health: WorldHealthBadge::Healthy,
            backup_count: 1,
            backups: vec![],
        }])
        .with_trials(vec![TrialGroup {
            id: "travel",
            trials: vec!["vehicles"],
        }]);
    t.set_build_info("v0.1 · wgpu");

    let list = collect_title(&t);
    let hints = list.hints();

    for want in ["功能试玩", "致谢"] {
        assert!(
            hints
                .iter()
                .any(|h| h.role == UiRole::Button && h.label == want && h.enabled),
            "缺少标题胶囊按钮语义节点: {want}, hints={hints:?}"
        );
    }
    assert!(
        hints
            .iter()
            .any(|h| h.role == UiRole::Label && h.label == "v0.1 · wgpu"),
        "缺少版本徽章语义节点: {hints:?}"
    );
    let cont = hints
        .iter()
        .find(|h| h.role == UiRole::Button && h.label.contains("继续游戏"))
        .expect("继续游戏按钮应包含可读标签");
    assert!(cont.label.contains("主世界"), "继续游戏应带最近世界摘要");

    let exit = hints
        .iter()
        .find(|h| h.role == UiRole::Button && h.label == "退出游戏")
        .expect("缺少退出游戏按钮语义节点");
    assert!(
        list.cmds.iter().any(|c| matches!(
            c,
            DrawCmd::FrameRounded { rect, color, .. }
                if (*rect == exit.rect) && color.3 > 0
        )),
        "退出游戏按钮应绘制可见边框，与热区一致"
    );
}

#[test]
fn create_world_exports_profile_tabs_terrain_and_pack_toggles() {
    let mut t = Title::new((1280.0, 800.0), Settings::default(), false)
        .with_available_packs(PackSelection::default());
    t.event(&UiEvent::Move { x: 100.0, y: 200.0 });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    // 若鼠标未落中按钮则直接用回车打开新建世界页。
    if !t.is_text_editing() {
        t.event(&UiEvent::Key(Key::Enter));
    }

    let list = collect_title(&t);
    let hints = list.hints();
    assert!(
        hints.iter().all(|h| !h.label.trim().is_empty()),
        "新建世界弹窗不应存在空 label 节点: {hints:?}"
    );

    let tabs: Vec<_> = hints.iter().filter(|h| h.role == UiRole::Tab).collect();
    assert_eq!(
        tabs.len(),
        8,
        "应包含版本、游戏模式和世界类型三组标签: {tabs:?}"
    );
    let want = [
        ("完整版", true),
        ("轻量版", false),
        ("空岛版", false),
        ("生存", true),
        ("创造", false),
        ("稳定（单线程）", true),
        ("测试（区域并行）", false),
        ("废城探险", false),
    ];
    for (tab, (label, checked)) in tabs.iter().zip(want) {
        assert_eq!(tab.label, label);
        assert_eq!(tab.checked, Some(checked));
    }

    let terrain = hints
        .iter()
        .find(|h| h.role == UiRole::Toggle && h.label == "地形：普通")
        .expect("地形开关应导出可读 label");
    assert!(terrain.enabled);
    assert_eq!(terrain.checked, Some(false));

    for pack in ["工厂", "库网", "农耕", "畜牧", "战斗"] {
        let node = hints
            .iter()
            .find(|h| h.role == UiRole::Toggle && h.label == pack)
            .unwrap_or_else(|| panic!("缺少可选包开关语义节点: {pack}"));
        assert_eq!(node.checked, Some(true));
        assert_eq!(node.value.as_deref(), Some("启用"));
    }

    // 切到“废城探险”后，地形开关应标记为禁用态。
    let exp_r = tabs[7].rect;
    t.event(&UiEvent::Move {
        x: exp_r.x + exp_r.w * 0.5,
        y: exp_r.y + exp_r.h * 0.5,
    });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    let exp_list = collect_title(&t);
    let exp_terrain = exp_list
        .hints()
        .iter()
        .find(|h| h.role == UiRole::Toggle && h.label.starts_with("地形："))
        .expect("废城探险下地形开关仍应可见");
    assert!(!exp_terrain.enabled);
}

#[test]
fn inventory_exports_readable_slot_and_dock_icon_button_labels() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut p = PlayerInv::new();
    p.inv.set(0, Some(stack(&w, "log", 7)));

    let mut ui = Ui::new((1280.0, 800.0), Settings::default());
    ui.enable_recipes();
    ui.open_inventory(false);

    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    ui.draw_screen(&d, &p, None, &mut list);
    let hints = list.hints();

    let interactive_empty: Vec<_> = hints
        .iter()
        .filter(|h| {
            matches!(
                h.role,
                UiRole::Button | UiRole::Toggle | UiRole::Tab | UiRole::Slot
            ) && h.label.trim().is_empty()
        })
        .collect();
    assert!(
        interactive_empty.is_empty(),
        "背包界面不应存在空 label 交互节点: {interactive_empty:?}"
    );

    let slots: Vec<_> = hints.iter().filter(|h| h.role == UiRole::Slot).collect();
    assert!(!slots.is_empty());
    let log_name = mw_ui::i18n::item_def_name(w.items.get(w.items.id("log").unwrap()));
    let occupied = slots
        .iter()
        .find(|h| h.label.contains(&log_name))
        .expect("已占用槽位应包含可读物品名称");
    assert_eq!(occupied.value.as_deref(), Some("7"));
    assert!(slots.iter().any(|h| h.label.contains("头盔")));
    assert!(slots.iter().any(|h| h.label.contains("空")));

    for want in [
        "上一页",
        "下一页",
        "搜索历史（点击展开，右键单条可删除）",
        "流体配方",
        "只看收藏",
    ] {
        assert!(
            hints
                .iter()
                .any(|h| h.role == UiRole::Button && h.label == want),
            "缺少背包查询栏图标按钮语义标签: {want}"
        );
    }

    // 窄屏折叠态下收藏栏展开按钮也应有非空标签。
    let mut narrow = Ui::new((640.0, 400.0), Settings::default());
    narrow.enable_recipes();
    narrow.open_inventory(false);
    let mut narrow_list = DrawList::default();
    narrow_list.set_collect_semantics(true);
    narrow.draw_screen(&d, &p, None, &mut narrow_list);
    assert!(
        narrow_list
            .hints()
            .iter()
            .any(|h| h.role == UiRole::Button && h.label == "收藏栏"),
        "窄屏收藏栏折叠按钮应有可读标签"
    );
}
