use super::*;

#[test]
fn low_tier_caps_effective_view_without_changing_saved_settings() {
    use mw_graphics::voxel::pack::Tier;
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
