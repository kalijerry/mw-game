//! 任务书编辑模式：入口只给管理员，增删改、拖节点、连前置都交回同一种编辑命令。

mod common;

use common::*;
use mw_items::PlayerInv;
use mw_ui::quests::{Command, Layer, Snapshot};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Settings, Ui, UiAction, UiEvent};

const BOOK: &str = r#"{
 "chapters": [{"id": "base:a", "title": "起步"}],
 "quests": [
  {"id": "base:one", "chapter": "base:a", "title": "甲任务", "pos": [0, 0],
   "tasks": [{"type": "check"}]},
  {"id": "base:two", "chapter": "base:a", "title": "乙任务", "pos": [2, 0],
   "requires": ["base:one"], "tasks": [{"type": "craft", "item": "workbench"}]}
 ]
}"#;

fn snapshot(can_edit: bool) -> Snapshot {
    Snapshot {
        revision: 1,
        player: 1,
        book: Some(Layer::from_json(BOOK).unwrap()),
        progress: Default::default(),
        can_edit,
        advancements: None,
        stats: None,
    }
}

struct Rig {
    ui: Ui,
    player: PlayerInv,
    world: World,
    /// 界面发出的全部编辑，按顺序叠在原书上就是服务端会得到的层。
    sent: Layer,
}

impl Rig {
    fn new(can_edit: bool) -> Self {
        let mut ui = Ui::new((960.0, 600.0), Settings::default());
        ui.set_quests(&snapshot(can_edit));
        assert!(ui.open_quests());
        Self {
            ui,
            player: PlayerInv::new(),
            world: world(),
            sent: Layer::from_json(BOOK).unwrap(),
        }
    }

    fn send(&mut self, ev: UiEvent) {
        let data = Data {
            items: &self.world.items,
            recipes: &self.world.recipes,
        };
        for action in self.ui.event(&ev, &data, &mut self.player, None) {
            if let UiAction::Quest(Command::Edit { edit }) = action {
                self.sent.apply(&edit);
            }
        }
    }

    fn press(&mut self, x: f32, y: f32) {
        self.send(UiEvent::Move { x, y });
        self.send(UiEvent::Press {
            button: Button::Left,
            shift: false,
        });
    }

    fn release(&mut self) {
        self.send(UiEvent::Release {
            button: Button::Left,
        });
    }

    fn click(&mut self, (x, y): (f32, f32)) {
        self.press(x, y);
        self.release();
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

    fn find(&self, label: &str) -> Option<(f32, f32)> {
        self.draw().cmds.iter().rev().find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 4.0)),
            _ => None,
        })
    }

    fn tap(&mut self, label: &str) {
        let at = self.find(label).unwrap_or_else(|| panic!("没画出 {label}"));
        self.click(at);
    }

    fn node(&self, id: &str) -> (f32, f32) {
        let r = self.ui.quests().unwrap().node_rect(id).expect(id);
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }

    fn quest(&self, id: &str) -> &mw_ui::quests::Quest {
        self.sent.quests.iter().find(|q| q.id == id).expect(id)
    }
}

fn t(key: &str) -> String {
    mw_ui::i18n::tr(key)
}

#[test]
fn only_admins_get_the_edit_button() {
    assert!(Rig::new(false).find(&t("ui.quest.edit")).is_none());
    assert!(Rig::new(true).find(&t("ui.quest.edit")).is_some());
}

#[test]
fn drag_link_rename_and_delete() {
    let mut rig = Rig::new(true);
    rig.tap(&t("ui.quest.edit"));

    // 拖节点换格子。
    let (x, y) = rig.node("base:two");
    rig.press(x, y);
    rig.send(UiEvent::Move { x, y: y + 112.0 });
    rig.release();
    assert_eq!(rig.quest("base:two").pos, [2, 2]);

    // 已经依赖甲的乙，再让甲依赖乙会成环，不发出去。
    rig.click(rig.node("base:one"));
    rig.tap(&t("ui.quest.edit.link"));
    rig.click(rig.node("base:two"));
    assert!(rig.quest("base:one").requires.is_empty());
    rig.tap(&t("ui.quest.edit.linking"));

    // 改标题：点输入框、删字、打字、回车。
    rig.tap("甲任务");
    for _ in 0..3 {
        rig.send(UiEvent::Key(Key::Backspace));
    }
    rig.send(UiEvent::Char('丙'));
    rig.send(UiEvent::Key(Key::Enter));
    assert_eq!(rig.quest("base:one").title.get("zh"), "丙");

    // 删任务要点两次。
    rig.tap(&t("ui.quest.edit.delete_quest"));
    assert!(rig.sent.remove.is_empty());
    rig.tap(&t("ui.quest.edit.confirm"));
    assert!(rig.sent.remove.contains("base:one"));
}

#[test]
fn new_quest_takes_an_item_from_the_list() {
    let mut rig = Rig::new(true);
    rig.tap(&t("ui.quest.edit"));
    rig.tap(&t("ui.quest.edit.new_quest"));
    rig.tap(&t("ui.quest.edit.add.craft"));
    for c in "workbench".chars() {
        rig.send(UiEvent::Char(c));
    }
    rig.send(UiEvent::Key(Key::Enter));
    let added = rig.sent.quests.last().unwrap();
    assert_eq!(added.chapter, "base:a");
    assert_eq!(added.tasks.len(), 1, "手动确认让位给正经条件");
    assert!(added.tasks[0].key().starts_with("craft "));
}

#[test]
fn chapters_of_one_group_sit_together() {
    let book = r#"{"chapters": [
      {"id": "base:a", "title": "甲章", "group": "底座", "order": 0},
      {"id": "base:b", "title": "乙章", "group": "蜂", "order": 1},
      {"id": "base:c", "title": "丙章", "group": "底座", "order": 2}]}"#;
    let mut rig = Rig::new(false);
    let mut snap = snapshot(false);
    snap.book = Some(Layer::from_json(book).unwrap());
    rig.ui.set_quests(&snap);
    // 别的组默认收着，点开才看得到里面的章节。
    assert!(rig.find("乙章").is_none());
    rig.tap("蜂");
    let y = |name| rig.find(name).unwrap().1;
    assert!(y("甲章") < y("丙章") && y("丙章") < y("乙章"));
    let heads = |name: &str| {
        let cmds = rig.draw().cmds;
        let text = |c: &&DrawCmd| matches!(c, DrawCmd::Text { text, .. } if text == name);
        cmds.iter().filter(text).count()
    };
    assert_eq!(heads("底座"), 1);
}
