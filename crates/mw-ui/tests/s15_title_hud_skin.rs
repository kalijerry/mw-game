//! S15 主界面图腾/导览轨、全屏子菜单与局内快捷栏/历练条/追踪清单像素皮肤槽位测试。

use mw_items::{BookmarkStore, GroupMode, PlayerInv};
use mw_ui::draw::DrawList;
use mw_ui::hud::{self, hotbar_bounds_rect};
use mw_ui::hud_tracker::HudTrackerConfig;
use mw_ui::settings::{UiBrightness, UiStyle};
use mw_ui::skin::Look;
use mw_ui::title::Title;
use mw_ui::{Data, NoticeLevel, Settings};

mod common;
use common::*;

fn skin_keys(list: &DrawList) -> Vec<&'static str> {
    list.skins.iter().map(|s| s.element).collect()
}

fn settings_for(look: Look) -> Settings {
    let mut s = Settings::default();
    match look {
        Look::Dark => {
            s.appearance.style = UiStyle::Modern;
            s.appearance.brightness = UiBrightness::Dark;
        }
        Look::Light => {
            s.appearance.style = UiStyle::Modern;
            s.appearance.brightness = UiBrightness::Light;
        }
        Look::Classic | Look::Raw => {
            s.appearance.style = UiStyle::Classic;
        }
        Look::Glass => s.appearance.style = UiStyle::Glass,
        Look::HighContrast => s.appearance.style = UiStyle::HighContrast,
    }
    s
}

#[test]
fn title_emits_pixel_emblem_menu_rail_buttons_and_toast_across_looks() {
    for look in [
        Look::Dark,
        Look::Light,
        Look::Classic,
        Look::Glass,
        Look::HighContrast,
    ] {
        for size in [(1280.0, 720.0), (640.0, 360.0)] {
            let mut title = Title::new(size, settings_for(look), false);
            title.set_build_info("v0.2.0 · Metal");
            title.push_toast("材质包已就绪", NoticeLevel::Info);
            title.event(&mw_ui::UiEvent::Tick { dt: 0.2 });
            let mut out = DrawList::default();
            title.draw(&mut out);
            let keys = skin_keys(&out);
            assert!(
                keys.contains(&"panel_menu"),
                "look={look:?} size={size:?} 缺少 panel_menu"
            );
            assert!(
                keys.contains(&"title_emblem"),
                "look={look:?} size={size:?} 缺少 title_emblem"
            );
            assert!(
                keys.contains(&"button_primary"),
                "look={look:?} size={size:?} 缺少 button_primary"
            );
            assert!(
                keys.contains(&"button"),
                "look={look:?} size={size:?} 缺少 button"
            );
            assert!(
                keys.contains(&"toast_frame"),
                "look={look:?} size={size:?} 缺少 toast_frame"
            );
            assert!(out.clips_balanced());
        }
    }
}

#[test]
fn hotbar_xp_and_tracker_emit_s15_pixel_skin_spans_without_overlap() {
    let w = world();
    let data = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut player = PlayerInv::new();
    player.inv.set(0, Some(stack(&w, "gear", 12)));

    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    hud::draw_with_state(
        &data,
        &player,
        (640.0, 360.0),
        true,
        Some(0.65),
        1.0,
        false,
        &mut out,
    );
    let keys = skin_keys(&out);
    assert!(keys.contains(&"crosshair"));
    assert!(keys.contains(&"hotbar_tray"));
    assert!(keys.contains(&"slot"));
    assert!(keys.contains(&"hotbar_selected"));
    assert!(keys.contains(&"bar_xp_bg"));
    assert!(keys.contains(&"bar_xp_fill"));

    let gear_id = w.items.id("gear").unwrap();
    let gear_rid = mw_items::lookup::how_to_make(&w.recipes, gear_id, &player.inv)[0]
        .0
        .id
        .clone();
    let mut bookmarks = BookmarkStore::default();
    let gid = bookmarks.create_group("齿轮备料", GroupMode::ChainMode);
    bookmarks.add_saved_recipe(Some(&gid), &gear_rid, "gear", 1, Default::default());
    bookmarks.group_mut(&gid).unwrap().pinned_hud = true;

    let tracker_cfg = HudTrackerConfig::default();
    let mut tracked_out = DrawList::default();
    let placed = hud::draw_with_tracker(
        &data,
        &player,
        &bookmarks,
        &tracker_cfg,
        (640.0, 360.0),
        true,
        &[],
        &mut tracked_out,
    )
    .expect("备料追踪清单应成功放置");
    let hotbar_avoid = hotbar_bounds_rect((640.0, 360.0), true);
    assert!(
        placed.intersect(hotbar_avoid).is_none(),
        "备料追踪清单与快捷栏安全区重叠：{placed:?} vs {hotbar_avoid:?}"
    );
    assert!(skin_keys(&tracked_out).contains(&"panel_hud"));
}
