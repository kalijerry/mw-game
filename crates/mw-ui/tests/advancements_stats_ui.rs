//! 暂停菜单进度里程碑树、统计面板与快照解锁弹窗队列测试。

use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};
use mw_ui::draw::DrawList;
use mw_ui::quests::{AdvProgress, Layer, MoveKind, PlayerStats, Progress, Snapshot};
use mw_ui::Settings;
use mw_ui::{Data, Key, Screen, Ui, UiEvent};

fn empty_data() -> (ItemRegistry, RecipeRegistry) {
    (
        ItemRegistry::from_json(r#"{"items":[]}"#).unwrap(),
        RecipeRegistry::default(),
    )
}

#[test]
fn pause_menu_opens_advancements_and_stats_and_queues_toasts() {
    let (items, recipes) = empty_data();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut ui = Ui::new((1280.0, 720.0), Settings::default());

    let mut adv = AdvProgress::default();
    let tree = mw_ui::quests::default_advancements();
    adv.record(&tree, mw_ui::quests::AdvEvent::Broke("log"), 100);
    adv.record(
        &tree,
        mw_ui::quests::AdvEvent::VisitedDim("base:cinder_rift"),
        200,
    );

    let mut stats = PlayerStats::default();
    stats.add_play_time_ms(65_000);
    stats.add_move_mm(MoveKind::Walk, 45_000);
    stats.add_straw_bed_sleep(2);
    stats.add_trade(3);
    stats.add_block_mined("log", 5);
    stats.add_block_placed("torch", 8);
    stats.add_mob_killed("wanderer", 2);

    let base_snap = Snapshot {
        revision: 1,
        player: 1,
        book: Some(Layer::default()),
        progress: Progress::default(),
        can_edit: false,
        advancements: Some(AdvProgress::default()),
        stats: Some(PlayerStats::default()),
    };
    ui.set_quests(&base_snap);
    assert!(ui.take_advancement_toasts().is_empty());

    let snap = Snapshot {
        revision: 1,
        player: 1,
        book: Some(Layer::default()),
        progress: Progress::default(),
        can_edit: false,
        advancements: Some(adv),
        stats: Some(stats),
    };
    ui.set_quests(&snap);
    let toasts = ui.take_advancement_toasts();
    assert_eq!(toasts.len(), 2);
    assert!(ui.take_advancement_toasts().is_empty());

    // 打开暂停菜单并验证进度/统计入口可进入并正常绘制。
    ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    let Screen::Menu(menu) = &mut ui.screen else {
        panic!("暂停菜单未打开");
    };
    menu.page = mw_ui::menu::Page::Advancements;
    let mut adv_draw = DrawList::default();
    menu.draw(&mut adv_draw);
    assert!(!adv_draw.cmds.is_empty());

    // 切标签并确认统计面板各页均可绘制。
    menu.event(&UiEvent::Key(Key::Right));
    assert_eq!(menu.advancements.tab, mw_ui::quests::AdvTab::CinderRift);
    menu.event(&UiEvent::Key(Key::Escape));
    assert_eq!(menu.page, mw_ui::menu::Page::Main);

    menu.page = mw_ui::menu::Page::Stats;
    let mut stats_draw = DrawList::default();
    menu.draw(&mut stats_draw);
    assert!(!stats_draw.cmds.is_empty());
    menu.event(&UiEvent::Key(Key::Right));
    assert_eq!(menu.stats.tab, mw_ui::stats_screen::StatsTab::Blocks);
    let mut blocks_draw = DrawList::default();
    menu.draw(&mut blocks_draw);
    assert!(!blocks_draw.cmds.is_empty());
    menu.event(&UiEvent::Key(Key::Right));
    assert_eq!(menu.stats.tab, mw_ui::stats_screen::StatsTab::Mobs);
    let mut mobs_draw = DrawList::default();
    menu.draw(&mut mobs_draw);
    assert!(!mobs_draw.cmds.is_empty());
}
