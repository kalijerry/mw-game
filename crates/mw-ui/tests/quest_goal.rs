//! 左上角任务书引导/追踪卡片数据生成与外部追踪去重回归测试。

mod common;

use common::*;
use mw_items::PlayerInv;
use mw_ui::quests::{Book, Event, Layer, Progress, Snapshot};
use mw_ui::{Data, DrawCmd, DrawList, QuestGoalView, Settings, Ui};

const BOOK: &str = r#"{
 "chapters": [
  {"id": "base:start", "title": {"zh": "立足", "en": "Foothold"}, "group": "底座", "order": 0}
 ],
 "quests": [
  {"id": "base:workbench", "chapter": "base:start", "title": {"zh": "工作台", "en": "Workbench"},
   "pos": [0, 0], "tasks": [{"type": "craft", "item": "workbench"}],
   "rewards": [{"type": "item", "item": "stick", "count": 4}]},
  {"id": "base:pick", "chapter": "base:start", "title": {"zh": "木镐", "en": "Wooden pick"},
   "pos": [1, 0], "requires": ["base:workbench"],
   "tasks": [{"type": "craft", "item": "wooden_pick"}],
   "rewards": [{"type": "xp", "amount": 5}]},
  {"id": "base:extra", "chapter": "base:start", "title": {"zh": "支线", "en": "Side"},
   "pos": [0, 1], "optional": true,
   "tasks": [{"type": "check"}]},
  {"id": "base:secret", "chapter": "base:start", "title": {"zh": "暗门", "en": "Hidden"},
   "pos": [2, 0], "hidden": true, "requires": ["base:pick"],
   "tasks": [{"type": "check"}]}
 ]
}"#;

const BIG: (f32, f32) = (960.0, 600.0);

fn snap(layer: Option<Layer>, progress: Progress, revision: u64) -> Snapshot {
    Snapshot {
        revision,
        player: 1,
        book: layer,
        progress,
        can_edit: false,
        advancements: None,
        stats: None,
    }
}

fn ui_with_book(tracked: Vec<&str>) -> (Ui, World, Layer, Book) {
    let settings = Settings {
        tracked_quests: tracked.into_iter().map(str::to_owned).collect(),
        ..Default::default()
    };
    let mut ui = Ui::new(BIG, settings);
    let layer = Layer::from_json(BOOK).expect("valid book");
    let (book, problems) = Book::build([&layer]);
    assert!(problems.is_empty(), "{problems:?}");
    ui.set_quests(&snap(Some(layer.clone()), Progress::default(), 1));
    (ui, world(), layer, book)
}

#[test]
fn auto_goal_advances_from_open_to_claimable_to_next_and_none() {
    let (mut ui, w, _layer, book) = ui_with_book(vec![]);
    let initial = ui.quest_goal(&w.items).expect("initial open quest");
    assert_eq!(
        initial,
        QuestGoalView {
            title: "立足 0/2".into(),
            body: "工作台\n合成 工作台 0/1".into(),
            tracked: false,
        }
    );

    // 合成工作台后先提示领奖，而非直接跳过未领奖任务。
    let mut progress = Progress::default();
    progress.record(&book, Event::Crafted("workbench", 1), 100);
    ui.set_quests(&snap(None, progress.clone(), 1));
    let claimable = ui.quest_goal(&w.items).expect("claimable quest");
    assert_eq!(claimable.title, "立足 1/2");
    assert_eq!(claimable.body, "工作台\n已完成，奖励待领");
    assert!(!claimable.tracked);

    // 领奖后切到下一个主线进行中任务（跳过可选支线）。
    let wb = book.quests().find(|q| q.id == "base:workbench").unwrap();
    progress.claim(wb, 1, &[]).unwrap();
    ui.set_quests(&snap(None, progress.clone(), 1));
    let next = ui.quest_goal(&w.items).expect("next open quest");
    assert_eq!(next.title, "立足 1/2");
    assert_eq!(next.body, "木镐\n合成 木镐 0/1");

    // 领奖木镐后隐藏任务解锁计入总数，先提示已解锁的主线任务。
    progress.record(&book, Event::Crafted("wooden_pick", 1), 200);
    let pick = book.quests().find(|q| q.id == "base:pick").unwrap();
    progress.claim(pick, 1, &[]).unwrap();
    ui.set_quests(&snap(None, progress.clone(), 1));
    let revealed = ui.quest_goal(&w.items).expect("revealed hidden quest");
    assert_eq!(revealed.title, "立足 2/3");
    assert!(revealed.body.starts_with("暗门\n"), "{revealed:?}");

    // 全部主线完成后，回退到剩余的可选进行中任务。
    let secret = book.quests().find(|q| q.id == "base:secret").unwrap();
    assert!(progress.check(secret, 300));
    ui.set_quests(&snap(None, progress.clone(), 1));
    let opt = ui.quest_goal(&w.items).expect("optional quest fallback");
    assert_eq!(opt.title, "立足 3/3");
    assert!(opt.body.starts_with("支线\n"), "{opt:?}");

    // 全部任务完成后返回 None，避免空卡片占屏。
    let extra = book.quests().find(|q| q.id == "base:extra").unwrap();
    assert!(progress.check(extra, 400));
    ui.set_quests(&snap(None, progress, 1));
    assert_eq!(ui.quest_goal(&w.items), None);
}

#[test]
fn tracked_quests_override_auto_skip_hidden_and_honor_external_flag() {
    // 只有隐藏且未解锁的追踪项时，自动回退到进行中的主线任务。
    let (ui_hidden, w, _, _) = ui_with_book(vec!["base:secret"]);
    let fallback = ui_hidden.quest_goal(&w.items).expect("fallback");
    assert!(!fallback.tracked);
    assert!(fallback.body.starts_with("工作台\n"));

    // 单个手动追踪任务：标题带任务名，正文直接给条件计数。
    let (ui_one, w, _, _) = ui_with_book(vec!["base:pick"]);
    assert_eq!(
        ui_one.quest_goal(&w.items),
        Some(QuestGoalView {
            title: "任务书 · 木镐".into(),
            body: "合成 木镐 0/1".into(),
            tracked: true,
        })
    );

    // 多条手动追踪任务：标题为“任务书”，正文列出各条。
    let (mut ui_multi, w, _, _) = ui_with_book(vec!["base:workbench", "base:pick"]);
    let multi = ui_multi.quest_goal(&w.items).expect("multi tracked");
    assert!(multi.tracked);
    assert_eq!(multi.title, "任务书");
    assert!(multi.body.contains("工作台\n合成 工作台 0/1"));
    assert!(multi.body.contains("木镐\n合成 木镐 0/1"));

    // 默认 standalone 模式仍由 mw-ui 绘制右侧追踪条；宿主接管左上角后不再重复绘制。
    let data = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let player = PlayerInv::new();
    let mut local_out = DrawList::default();
    ui_multi.draw_hud_with_state(&data, &player, BIG, true, None, 1.0, &mut local_out);
    assert!(local_out
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "工作台")));

    ui_multi.set_quest_tracker_external(true);
    let mut ext_out = DrawList::default();
    ui_multi.draw_hud_with_state(&data, &player, BIG, true, None, 1.0, &mut ext_out);
    assert!(!ext_out
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "工作台")));
}

#[test]
fn truncates_long_task_lists_with_overflow_count() {
    let json = r#"{
     "chapters": [{"id": "base:s", "title": "备料", "group": "底座", "order": 0}],
     "quests": [{
      "id": "base:many", "chapter": "base:s", "title": "一次备齐", "pos": [0, 0],
      "tasks": [
       {"type": "craft", "item": "workbench"},
       {"type": "craft", "item": "wooden_pick"},
       {"type": "craft", "item": "chest"},
       {"type": "craft", "item": "furnace"},
       {"type": "craft", "item": "torch"}
      ]
     }]
    }"#;
    let mut ui = Ui::new(BIG, Settings::default());
    let layer = Layer::from_json(json).unwrap();
    ui.set_quests(&snap(Some(layer), Progress::default(), 1));
    let w = world();
    let goal = ui.quest_goal(&w.items).expect("goal");
    let lines: Vec<&str> = goal.body.lines().collect();
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines[0], "一次备齐");
    assert_eq!(lines[4], "+2");
}
