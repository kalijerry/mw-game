//! 无窗口菜单：经真实键盘和鼠标事件跨过全部七段，核对存盘、切档与撤销。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

fn press(menu: &mut Menu, key: Key, count: usize) {
    for _ in 0..count {
        menu.event(&UiEvent::Key(key));
    }
}

fn click(menu: &mut Menu, name: &str, x: f32, dy: f32) {
    let mut list = DrawList::default();
    menu.draw(&mut list);
    let label = tr(&format!("picture.name.{name}"));
    let y = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { y, text, .. } if text.starts_with(&label) => Some(*y),
            _ => None,
        })
        .unwrap_or_else(|| panic!("未显示 {label}"));
    menu.event(&UiEvent::Move { x, y: y + dy });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });
}

fn open_grade() -> Menu {
    let mut menu = Menu::new((480., 720.), Settings::default());
    menu.page = Page::Settings;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200., 24.);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 2);
    press(&mut menu, Key::Down, 4);
    click(&mut menu, "open_grade", 240., 4.);
    menu
}

#[test]
fn seven_stage_controls_and_saved_channels() {
    let mut menu = open_grade();
    let original = menu.settings.shaders;
    let mut position = 0;
    // 只用键盘编辑，通道选择不会改写其他通道。
    for index in [5, 14, 20, 21, 25, 27, 33, 39, 43, 44] {
        press(&mut menu, Key::Down, index - position);
        press(&mut menu, Key::Right, 1);
        position = index;
    }
    let p = menu.settings.look.grade;
    assert_eq!(p.basic[0], 1);
    assert_eq!(p.zones[0], [0, 1]);
    assert_eq!(p.hsl[1], [1, 0, 0]);
    assert_eq!(p.hsl[0], [0; 3]);
    assert_eq!(p.levels[1], [100, 101, 100, 100]);
    assert_eq!(p.curve[3], 51);
    assert_eq!(p.split[0], [0, 1]);
    assert_eq!(p.cdl[0], [100, 101, 100]);
    assert!(!p.is_neutral());
    click(&mut menu, "grade_slope", 330., 24.);
    assert!(menu.settings.look.grade.cdl[0][1] > 110);
    assert_eq!(menu.settings.shaders, original);
    let s = &mut menu.settings;
    let expected = s.look.grade;
    s.select_preset(mw_ui::settings::ShaderTier::Top);
    assert_eq!(
        Settings::from_json(&s.to_json()).unwrap().look.grade,
        expected
    );
}

#[test]
fn bypass_retains_values_and_undo_restores_neutral() {
    let mut menu = open_grade();
    press(&mut menu, Key::Down, 5);
    click(&mut menu, "grade_temp", 340., 24.);
    assert!(menu.settings.look.grade.basic[0] > 0);
    click(&mut menu, "grade_base", 130., 24.);
    assert!(!menu.settings.look.grade.enabled[0]);
    assert!(menu.settings.look.is_neutral());
    assert!(menu.settings.look.grade.basic[0] > 0);
    click(&mut menu, "undo", 240., 4.);
    assert_eq!(menu.settings.look.grade, Default::default());
}

#[test]
fn curve_cannot_cross_neighbors_and_old_profiles_remain_neutral() {
    let mut menu = open_grade();
    press(&mut menu, Key::Down, 33);
    click(&mut menu, "grade_p50", 400., 24.);
    assert_eq!(menu.settings.look.grade.curve, [0, 10, 25, 75, 75, 90, 100]);
    let old = Settings::from_json(r#"{"look":{"strength":0.6}}"#).unwrap();
    assert!(old.look.grade.is_neutral());
    let corrupt =
        Settings::from_json(r#"{"look":{"grade":{"curve":[-4,80,5,0,45,90,140],"band":200}}}"#)
            .unwrap();
    assert_eq!(corrupt.look.grade.curve, [0, 80, 80, 80, 80, 90, 100]);
    assert_eq!(corrupt.look.grade.band, 7);
}

#[test]
fn drag_the_actual_shadow_wheel_cartesian_to_polar() {
    let mut menu = open_grade();
    press(&mut menu, Key::Down, 13);
    let mut list = DrawList::default();
    menu.draw(&mut list);
    let [x, y] = list
        .cmds
        .iter()
        .find_map(|cmd| match cmd {
            DrawCmd::Sector {
                center,
                outer_radius,
                ..
            } if *outer_radius == 17. => Some(*center),
            _ => None,
        })
        .expect("暗部色轮可见");
    menu.event(&UiEvent::Move { x: x + 7., y });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(menu.settings.look.grade.zones[0], [0, 47]);
    menu.event(&UiEvent::Move { x, y: y + 15. });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });
    assert_eq!(menu.settings.look.grade.zones[0], [90, 100]);
    assert_eq!(menu.settings.look.grade.zones[1], [0, 0]);
}
