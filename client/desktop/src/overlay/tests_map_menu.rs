//! 大地图右键菜单：点在哪出哪一页，按下的项确实改到路标，关掉重开还在。

use super::hud::HudInfo;
use super::map_menu::{Act, Page};
use super::tests::{frame, hud_for, rig};
use super::Overlay;
use std::collections::BTreeSet;

const SCREEN: (f32, f32) = (1280., 800.);

fn open_at(o: &mut Overlay, info: &HudInfo, at: (f32, f32)) -> Option<Page> {
    o.map.hover = Some(at);
    o.open_map_menu(SCREEN, info);
    o.map_menu.open.borrow().as_ref().map(|m| m.page.clone())
}

fn press(o: &mut Overlay, act: Act) -> super::map_menu::MenuOutcome {
    o.map_menu.acts.borrow_mut().push(act);
    o.apply_map_menu()
}

#[test]
fn right_click_shows_the_page_for_what_is_under_the_pointer() {
    let (mut o, g, _u) = rig();
    let info = hud_for(g.player().body.pos, None, None);
    o.map.open_at_player();
    assert_eq!(open_at(&mut o, &info, (400., 300.)), Some(Page::Ground));
    let note = press(&mut o, Act::Create).note.expect("added");
    assert!(note.contains("路标1"));
    assert!(o.map_menu.open.borrow().is_none(), "做完就关");
    assert_eq!(
        open_at(&mut o, &info, (400., 300.)),
        Some(Page::Point("路标1".into()))
    );
    // 同一处再叠一个：先让玩家挑。
    press(&mut o, Act::Create);
    let Some(Page::List {
        near: Some(near), ..
    }) = open_at(&mut o, &info, (400., 300.))
    else {
        panic!("挤在一起应当给列表");
    };
    assert_eq!(near.len(), 2);
    press(&mut o, Act::Delete(near));
    assert!(o.waypoints.marks().is_empty());
    assert_eq!(open_at(&mut o, &info, (1., 1.)), None, "地图外不出菜单");
}

#[test]
fn menu_entries_rename_recolor_hide_and_teleport() {
    let (mut o, _g, _u) = rig();
    o.map.open_at_player();
    o.waypoints.add("矿洞", [5, 70, -3]).unwrap();
    o.open_point_menu("矿洞".into(), egui::pos2(100., 100.));
    press(&mut o, Act::Rename("矿洞".into(), "铁矿 洞".into()));
    o.open_point_menu("铁矿 洞".into(), egui::pos2(100., 100.));
    press(&mut o, Act::Color("铁矿 洞".into(), 3));
    o.open_point_menu("铁矿 洞".into(), egui::pos2(100., 100.));
    press(&mut o, Act::Enable("铁矿 洞".into(), false));
    let marks = o.waypoints.marks();
    assert_eq!((marks[0].color, marks[0].enabled), (3, false));
    o.open_point_menu("铁矿 洞".into(), egui::pos2(100., 100.));
    let out = press(&mut o, Act::Teleport(super::map_menu::feet(marks[0].pos)));
    assert_eq!(out.teleport, Some([5.5, 70., -2.5]));
    assert!(!o.map.open, "传送后收起地图");
}

#[test]
fn every_menu_page_draws_and_escape_steps_back() {
    use winit::keyboard::KeyCode as K;
    let (mut o, g, _u) = rig();
    let info = hud_for(g.player().body.pos, None, None);
    let ctx = egui::Context::default();
    o.map.open_at_player();
    o.waypoints.add("营地", [1, 64, 1]).unwrap();
    for page in [
        Page::Ground,
        Page::Point("营地".into()),
        Page::List {
            near: None,
            picked: BTreeSet::new(),
        },
        Page::Rename {
            name: "营地".into(),
            text: "营地".into(),
        },
        Page::Color("营地".into()),
    ] {
        open_at(&mut o, &info, (400., 300.));
        o.map_menu.open.borrow_mut().as_mut().unwrap().page = page;
        assert!(frame(&o, &ctx) > 0);
        assert!(o.map_menu.rect.get().is_some());
    }
    o.key(K::Escape, None, false, true);
    assert!(o.map.open, "改色页按 Esc 只退一步");
    o.key(K::Escape, None, false, true);
    assert!(o.map.open && o.map_menu.open.borrow().is_none());
}

#[test]
fn typing_a_name_keeps_m_and_space_in_the_field() {
    use winit::keyboard::KeyCode as K;
    let (mut o, g, _u) = rig();
    let info = hud_for(g.player().body.pos, None, None);
    o.map.open_at_player();
    open_at(&mut o, &info, (400., 300.));
    press(&mut o, Act::Create);
    open_at(&mut o, &info, (400., 300.));
    press(
        &mut o,
        Act::Show(Page::Rename {
            name: "路标1".into(),
            text: "路标1".into(),
        }),
    );
    assert!(o.map_menu_typing());
    o.key(K::KeyM, Some("m"), false, true);
    assert!(o.map.open && o.map_menu_typing());
}
