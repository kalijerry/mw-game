use super::*;

#[test]
fn low_tier_caps_effective_view_without_changing_saved_settings() {
    assert_eq!(
        effective_view(Tier::Low, 12, 10),
        (LOW_VIEW_CHUNKS, LOW_VIEW_CHUNKS)
    );
    assert_eq!(effective_view(Tier::Low, 6, 5), (6, 5));
    assert_eq!(effective_view(Tier::Baseline, 12, 10), (12, 10));
    assert_eq!(effective_view(Tier::High, 16, 12), (16, 12));
    let s = mw_ui::Settings {
        shaders: mw_ui::settings::ShaderTier::Low,
        render_distance: 16,
        detail_distance: 12,
        ..Default::default()
    };
    assert_eq!(view_config_for(&s, 1).radius_h, LOW_VIEW_CHUNKS);
    assert_eq!(s.render_distance, 16);
}

#[test]
fn fast_raster_preserves_full_view_and_saved_decorations() {
    let s = mw_ui::Settings {
        shaders: mw_ui::settings::ShaderTier::Low,
        render_distance: 32,
        detail_distance: 12,
        bushy_leaves: true,
        ground_cover: mw_ui::settings::GroundCover::Lush,
        ..Default::default()
    };
    let saved = s.to_json();
    let tier = startup_tier(Tier::Baseline, s.shaders, true);
    let view = effective_view(tier, s.render_distance, crate::fast_raster::DETAIL_LIMIT);
    assert_eq!(view, (32, 6));
    assert_eq!(decorations(&s, true), (0, [0; 3], false));
    assert_eq!(s.to_json(), saved);
    assert_eq!(view_config_for(&s, 3).radius_h, LOW_VIEW_CHUNKS);
    assert_eq!(decorations(&s, false).0, BUSHY_CHUNKS);
    assert_eq!(decorations(&s, false).1, [5, 3, 0]);
}

#[cfg(feature = "factory")]
#[test]
fn factory_budget_preserves_room_for_stream_and_main() {
    for n in 1..=128 {
        let budget = desktop_budget(mw_play::ThreadMode::Auto, n);
        assert_eq!(budget.sim > 1, n >= 4);
        assert!(budget.chunks >= 1 && budget.reserved >= 1);
        assert!(budget.sim + budget.chunks + budget.reserved <= n.max(3));
    }
}

#[test]
fn manual_view_and_request_use_the_same_budget() {
    let settings = mw_ui::Settings {
        thread_auto: false,
        sim_threads: 4,
        chunk_threads: 3,
        ..Default::default()
    };
    let (requested, cfg) = requested_view(&settings);
    assert_eq!((requested.sim, requested.chunks), (4, 3));
    assert_eq!((cfg.threads, cfg.max_generating), (3, 12));
}

#[test]
fn window_opened_by_right_click_ignores_that_press() {
    let pos = egui::pos2(40., 40.);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut events = vec![egui::Event::PointerMoved(pos), button(true), button(false)];
    drop_opening_press(&mut events);
    let out = mw_uipaint::Translator::new(1.).translate_in(&events, 0., false, true);
    assert!(out.iter().all(|e| e.press_info().is_none()), "{out:?}");
    // 指针位置要留下，不然新窗口里不动鼠标就点不中。
    assert!(out.iter().any(|e| matches!(e, mw_ui::UiEvent::Move { .. })));
}
