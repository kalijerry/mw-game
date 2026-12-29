//! 任务书窗口：打开、切章节、拖动缩放、搜索、详情操作、追踪和大量任务。

mod common;

use common::*;
use mw_items::PlayerInv;
use mw_ui::quests::{Book, Command, Layer, Progress, Snapshot};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Screen, Settings, Ui, UiAction, UiEvent};

const BIG: (f32, f32) = (960.0, 600.0);

const BOOK: &str = r#"{
 "chapters": [
  {"id": "base:a", "title": "起步", "group": "底座", "order": 0},
  {"id": "base:b", "title": "冶炼", "group": "底座", "order": 1}
 ],
 "quests": [
  {"id": "base:one", "chapter": "base:a", "title": "原木", "pos": [0, 0],
   "tasks": [{"type": "check"}], "rewards": [{"type": "xp", "amount": 5}]},
  {"id": "base:two", "chapter": "base:a", "title": "工作台", "pos": [2, 0],
   "requires": ["base:one"], "tasks": [{"type": "craft", "item": "workbench"}]},
  {"id": "base:secret", "chapter": "base:a", "title": "暗门", "pos": [4, 0], "hidden": true,
   "requires": ["base:two"], "tasks": [{"type": "check"}]},
  {"id": "base:far", "chapter": "base:b", "title": "熔炉", "pos": [0, 0],
   "tasks": [{"type": "submit", "item": "workbench", "count": 2}]}
 ]
}"#;

fn snapshot(layer: Layer, progress: Progress) -> Snapshot {
    Snapshot {
        revision: 1,
        player: 1,
        book: Some(layer),
        progress,
        can_edit: false,
        advancements: None,
        stats: None,
    }
}

struct Rig {
    ui: Ui,
    player: PlayerInv,
    world: World,
}

impl Rig {
    fn new() -> Self {
        let mut ui = Ui::new(BIG, Settings::default());
        ui.set_quests(&snapshot(
            Layer::from_json(BOOK).unwrap(),
            Progress::default(),
        ));
        assert!(ui.open_quests());
        Self {
            ui,
            player: PlayerInv::new(),
            world: world(),
        }
    }

    fn send(&mut self, ev: UiEvent) -> Vec<UiAction> {
        let data = Data {
            items: &self.world.items,
            recipes: &self.world.recipes,
        };
        self.ui.event(&ev, &data, &mut self.player, None)
    }

    fn click(&mut self, x: f32, y: f32) -> Vec<UiAction> {
        self.send(UiEvent::Move { x, y });
        let mut out = self.send(UiEvent::Press {
            button: Button::Left,
            shift: false,
        });
        out.extend(self.send(UiEvent::Release {
            button: Button::Left,
        }));
        out
    }

    fn node(&self, id: &str) -> (f32, f32) {
        let r = self.ui.quests().unwrap().node_rect(id).expect(id);
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }

    fn draw(&self) -> DrawList {
        let data = Data {
            items: &self.world.items,
            recipes: &self.world.recipes,
        };
        let mut out = DrawList::default();
        self.ui.draw_screen(&data, &self.player, None, &mut out);
        out
    }

    /// 写着这几个字的文字中心附近。
    fn find(&self, label: &str) -> Option<(f32, f32)> {
        self.draw().cmds.iter().rev().find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text.contains(label) => Some((*x + 2.0, *y + 4.0)),
            _ => None,
        })
    }

    fn press_text(&mut self, label: &str) -> Vec<UiAction> {
        let (x, y) = self.find(label).unwrap_or_else(|| panic!("没画出 {label}"));
        self.click(x, y)
    }

    fn selected(&self) -> Option<String> {
        self.ui.quests().unwrap().selected().map(str::to_owned)
    }
}

#[test]
fn click_a_node_then_check_it_and_claim_the_reward() {
    let mut rig = Rig::new();
    let (x, y) = rig.node("base:one");
    rig.click(x, y);
    assert_eq!(rig.selected().as_deref(), Some("base:one"));
    let acts = rig.press_text("确认完成");
    assert!(acts.contains(&UiAction::Quest(Command::Check {
        quest: "base:one".into()
    })));

    let layer = Layer::from_json(BOOK).unwrap();
    let book = Book::build([&layer]).0;
    let mut progress = Progress::default();
    assert!(progress.check(book.quest("base:one").unwrap(), 0));
    let done = rig.ui.set_quests(&snapshot(layer, progress));
    assert_eq!(done, ["原木"]);
    assert_eq!(
        rig.selected().as_deref(),
        Some("base:one"),
        "刷新不丢选中项"
    );
    let acts = rig.press_text("领取");
    assert!(acts.iter().any(|a| matches!(a, UiAction::Quest(_))));
    assert!(rig.find("全部领取 (1)").is_some());
}

#[test]
fn hidden_quests_stay_out_of_sight_until_unlocked() {
    let rig = Rig::new();
    let quests = rig.ui.quests().unwrap();
    assert!(quests.node_rect("base:two").is_some());
    assert!(quests.node_rect("base:secret").is_none());
}

#[test]
fn switching_chapters_shows_that_chapter_and_reopening_keeps_it() {
    let mut rig = Rig::new();
    rig.press_text("冶炼");
    assert!(rig.ui.quests().unwrap().node_rect("base:far").is_some());
    assert!(rig
        .send(UiEvent::Key(Key::Escape))
        .contains(&UiAction::Closed));
    assert!(matches!(rig.ui.screen, Screen::Hud));
    assert!(rig.ui.open_quests());
    assert!(rig.ui.quests().unwrap().node_rect("base:far").is_some());
}

#[test]
fn dragging_pans_without_selecting_and_the_wheel_zooms_about_the_pointer() {
    let mut rig = Rig::new();
    let before = rig.node("base:one");
    rig.send(UiEvent::Move {
        x: before.0,
        y: before.1,
    });
    rig.send(UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    rig.send(UiEvent::Move {
        x: before.0 + 60.0,
        y: before.1 + 30.0,
    });
    rig.send(UiEvent::Release {
        button: Button::Left,
    });
    let after = rig.node("base:one");
    assert!((after.0 - before.0 - 60.0).abs() < 0.5 && (after.1 - before.1 - 30.0).abs() < 0.5);
    assert_eq!(rig.selected(), None);

    rig.send(UiEvent::Scroll(-2));
    assert!(rig.ui.quests().unwrap().zoom() > 1.2);
    let zoomed = rig.node("base:one");
    assert!((zoomed.0 - after.0).abs() < 1.0, "指针下的节点不动");
}

#[test]
fn search_finds_by_item_name_and_jumps_across_chapters() {
    let mut rig = Rig::new();
    rig.press_text("搜索任务或物品");
    assert!(rig.ui.quests().unwrap().typing());
    for c in "熔炉".chars() {
        rig.send(UiEvent::Char(c));
    }
    rig.send(UiEvent::Key(Key::Enter));
    assert_eq!(rig.selected().as_deref(), Some("base:far"));
    assert!(rig.ui.quests().unwrap().node_rect("base:far").is_some());
}

#[test]
fn clicking_a_required_item_opens_recipes_and_closing_returns() {
    let mut rig = Rig::new();
    let (x, y) = rig.node("base:two");
    rig.click(x, y);
    rig.press_text("合成 ");
    assert!(matches!(rig.ui.screen, Screen::Recipes(_)));
    let acts = rig.send(UiEvent::Key(Key::Escape));
    assert!(!acts.contains(&UiAction::Closed));
    assert!(matches!(rig.ui.screen, Screen::Quests));
}

#[test]
fn clicking_the_selected_node_again_opens_its_recipe() {
    let mut rig = Rig::new();
    let (x, y) = rig.node("base:two");
    rig.click(x, y);
    assert!(matches!(rig.ui.screen, Screen::Quests));
    let (x, y) = rig.node("base:two");
    rig.click(x, y);
    assert!(matches!(rig.ui.screen, Screen::Recipes(_)));
    rig.send(UiEvent::Key(Key::Escape));
    assert!(matches!(rig.ui.screen, Screen::Quests));
    assert_eq!(rig.selected().as_deref(), Some("base:two"));
}

#[test]
fn tracked_quests_are_saved_and_listed_on_the_hud() {
    let mut rig = Rig::new();
    let (x, y) = rig.node("base:two");
    rig.click(x, y);
    assert!(rig.press_text("追踪").contains(&UiAction::QuestTracked));
    assert_eq!(rig.ui.settings.tracked_quests, ["base:two"]);
    rig.ui.close();
    let data = Data {
        items: &rig.world.items,
        recipes: &rig.world.recipes,
    };
    let mut out = DrawList::default();
    rig.ui
        .draw_hud_with_state(&data, &rig.player, BIG, true, None, 1.0, &mut out);
    assert!(out
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "工作台")));
}

#[test]
fn five_thousand_quests_in_one_chapter_stay_cheap() {
    let mut layer = Layer::from_json(BOOK).unwrap();
    let template = layer.quests[0].clone();
    layer.quests = (0..5000i16)
        .map(|i| {
            let mut q = template.clone();
            q.id = format!("base:q{i:04}");
            q.title = mw_ui::quests::Text::One(format!("任务 {i}"));
            q.pos = [(i % 100) * 2, (i / 100) * 2];
            if i % 100 != 0 {
                q.requires = vec![format!("base:q{:04}", i - 1)];
            }
            q
        })
        .collect();
    let mut rig = Rig::new();
    rig.ui.set_quests(&snapshot(layer, Progress::default()));
    let start = std::time::Instant::now();
    let mut most = 0;
    for _ in 0..20 {
        most = most.max(rig.draw().cmds.len());
    }
    println!("画一帧最多 {most} 条命令，平均 {:?}", start.elapsed() / 20);
    assert!(most < 2000, "只画看得见的部分：{most}");

    // 缩到最小时节点最多。
    rig.send(UiEvent::Move { x: 500.0, y: 300.0 });
    for _ in 0..20 {
        rig.send(UiEvent::Scroll(1));
    }
    let far = rig.draw().cmds.len();
    println!("最小缩放 {far} 条命令");
    assert!(far < 8000, "{far}");

    rig.press_text("搜索任务或物品");
    let start = std::time::Instant::now();
    for c in "任务 4999".chars() {
        rig.send(UiEvent::Char(c));
    }
    println!("搜索逐字输入用时 {:?}", start.elapsed());
    rig.send(UiEvent::Key(Key::Enter));
    assert_eq!(rig.selected().as_deref(), Some("base:q4999"));
}
