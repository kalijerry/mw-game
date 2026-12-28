//! 按键页按场景查看、改键、恢复默认和写死的键。

use mw_items::PlayerInv;
use mw_ui::{Action, Button, Data, DrawCmd, DrawList, Key, Settings, Ui, UiEvent};
mod common;
use common::*;

struct Page {
    ui: Ui,
    inv: PlayerInv,
}

impl Page {
    fn send(&mut self, ev: UiEvent) {
        let w = world();
        let d = Data {
            items: &w.items,
            recipes: &w.recipes,
        };
        self.ui.event(&ev, &d, &mut self.inv, None);
    }

    fn draw(&self) -> DrawList {
        let w = world();
        let d = Data {
            items: &w.items,
            recipes: &w.recipes,
        };
        let mut list = DrawList::default();
        self.ui.draw(&d, &self.inv, None, &mut list);
        list
    }

    fn has(&self, label: &str) -> bool {
        self.draw().texts().any(|t| t == label)
    }

    /// 点写着 `label` 的地方，横向偏 `dx`。
    fn click(&mut self, label: &str, dx: f32) {
        let (x, y) = self
            .draw()
            .cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("缺少 {label}"));
        self.send(UiEvent::Move {
            x: x + dx,
            y: y + 6.0,
        });
        let button = Button::Left;
        self.send(UiEvent::Press {
            button,
            shift: false,
        });
        self.send(UiEvent::Release { button });
    }

    fn open(settings: Settings) -> Self {
        let mut p = Page {
            ui: Ui::new(SIZE, settings),
            inv: PlayerInv::new(),
        };
        p.send(UiEvent::Key(Key::Escape));
        for label in ["设置", "操作", "按键设置…"] {
            p.click(label, 0.0);
        }
        p
    }
}

#[test]
fn every_scene_has_a_tab_and_lists_its_own_and_inherited_actions() {
    let mut p = Page::open(Settings::default());
    for tab in [
        "全部",
        "通用",
        "走动",
        "飞行",
        "地面",
        "水上",
        "空中",
        "指挥台",
        "地图",
        "窗口",
        "工具",
    ] {
        assert!(p.has(tab), "缺页签 {tab}");
    }
    p.click("飞行", 0.0);
    assert!(p.has(&mw_ui_name(Action::Dash)));
    assert!(p.has(&mw_ui_name(Action::Forward)), "继承步行的动作");
    p.click("地面", 0.0);
    // 列表一屏放不下，用搜索框找。
    p.click("名称、拼音或按键", 0.0);
    for c in "视角".chars() {
        p.send(UiEvent::Char(c));
    }
    assert!(p.has(&mw_ui_name(Action::CameraView)), "放行到载具的动作");
    for _ in 0..2 {
        p.send(UiEvent::Key(Key::Backspace));
    }
    for c in "前".chars() {
        p.send(UiEvent::Char(c));
    }
    assert!(!p.has(&mw_ui_name(Action::Forward)), "步行动作车上按不到");
}

fn mw_ui_name(a: Action) -> String {
    let id = a.id();
    mw_ui::i18n::tr(&format!("key.action.{}", id.trim_start_matches("mw:")))
}

#[test]
fn only_clashes_inside_one_scene_are_flagged() {
    let mut s = Settings::default();
    // 飞行层的冲刺和步行层的前进同键：是覆盖，不是冲突。
    s.keys.rebind(Action::Dash, "KeyW");
    let mut p = Page::open(s.clone());
    p.click("只看冲突", 0.0);
    assert!(p.has("没有符合条件的动作"));
    // 同在步行层就标出来。
    s.keys.rebind(Action::Back, "KeyW");
    let mut p = Page::open(s);
    p.click("只看冲突", 0.0);
    assert!(p.has(&mw_ui_name(Action::Forward)));
    assert!(p.has(&mw_ui_name(Action::Back)));
    assert!(!p.has(&mw_ui_name(Action::Dash)));
}

#[test]
fn resetting_one_scene_leaves_the_others_alone() {
    let mut s = Settings::default();
    s.keys.rebind(Action::Forward, "ArrowUp");
    s.keys.rebind(Action::Dash, "KeyL");
    s.keys.rebind(Action::Inventory, "KeyL");
    let mut p = Page::open(s);
    // “全部”页下这个按钮是灰的。
    p.click("本场景默认", 0.0);
    assert_eq!(p.ui.settings.keys.key(Action::Forward), "ArrowUp");
    p.click("走动", 0.0);
    p.click("本场景默认", 0.0);
    let keys = &p.ui.settings.keys;
    assert_eq!(keys.key(Action::Forward), "KeyW");
    assert_eq!(keys.key(Action::Dash), "KeyL");
    assert_eq!(keys.key(Action::Inventory), "KeyL");
}

#[test]
fn searching_is_not_limited_to_the_key_picked_on_the_board() {
    let mut p = Page::open(Settings::default());
    p.click("F4", 0.0);
    assert!(!p.has(&mw_ui_name(Action::Drop)), "只看绑在 F4 上的动作");
    p.click("名称、拼音或按键", 0.0);
    for c in "丢出".chars() {
        p.send(UiEvent::Char(c));
    }
    assert!(p.has(&mw_ui_name(Action::Drop)), "搜的是整个列表");
    // 反过来点一个键，搜索词让位。
    p.click("F4", 0.0);
    assert!(p.has("任务书"));
}

#[test]
fn actions_are_found_by_pinyin_initials_and_key_name() {
    for word in ["任务书", "renwushu", "rws", "F4"] {
        let mut p = Page::open(Settings::default());
        p.click("名称、拼音或按键", 0.0);
        for c in word.chars() {
            p.send(UiEvent::Char(c));
        }
        assert!(p.has("任务书"), "搜 {word}");
        assert!(!p.has(&mw_ui_name(Action::Drop)), "搜 {word}");
    }
}

#[test]
fn delete_and_backspace_bind_and_only_the_row_button_unbinds() {
    let mut p = Page::open(Settings::default());
    p.click("名称、拼音或按键", 0.0);
    for c in "丢出".chars() {
        p.send(UiEvent::Char(c));
    }
    for key in ["Delete", "Backspace"] {
        p.click(&mw_ui_name(Action::Drop), 60.0);
        assert!(p.ui.listening_key());
        p.ui.bind_key(key);
        assert_eq!(p.ui.settings.keys.key(Action::Drop), key);
    }
    p.click("×", 0.0);
    assert_eq!(p.ui.settings.keys.key(Action::Drop), "");
}

#[test]
fn fixed_keys_are_listed_and_cannot_be_changed() {
    let mut p = Page::open(Settings::default());
    p.click("通用", 0.0);
    assert!(p.has("打字和菜单里的编辑键"));
    p.click("返回和暂停", 60.0);
    assert!(!p.ui.listening_key());
    assert!(p.has("这个键是写死的，不能改"));
}
