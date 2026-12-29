use mw_cheats::{
    BossBarColor, BossBarRegistry, BossBarStyle, TitlePhase, TitleState, TitleTimes,
    DEFAULT_ACTIONBAR_TICKS,
};

#[test]
fn bossbar_clamping_styles_and_visibility() {
    let mut reg = BossBarRegistry::new();
    assert!(reg.create("zero", "Zero", 0).is_err());
    assert!(reg.create("", "Empty", 10).is_err());
    assert!(reg.create("bad id", "Bad", 10).is_err());

    reg.create("warden", "Ancient Guard", 100).unwrap();
    assert!(reg.create("warden", "Dup", 100).is_err());
    let bar = reg.get_mut("warden").unwrap();
    assert_eq!(bar.value(), 100);
    assert!((bar.progress() - 1.0).abs() < f64::EPSILON);

    bar.color = BossBarColor::from_word("PURPLE").unwrap();
    bar.style = BossBarStyle::from_word("notched_10").unwrap();
    assert_eq!(bar.style.segments(), 10);

    // 数值裁剪与最大值下裁。
    bar.set_value(250);
    assert_eq!(bar.value(), 100);
    assert!(bar.set_max(0).is_err());
    bar.set_max(50).unwrap();
    assert_eq!(bar.value(), 50);
    bar.set_value(25);
    assert!((bar.progress() - 0.5).abs() < f64::EPSILON);

    // 目标集合与总可见开关。
    bar.add_target("p1").unwrap();
    bar.add_target("p2").unwrap();
    assert_eq!(reg.visible_for("p1").len(), 1);
    assert_eq!(reg.visible_for("p3").len(), 0);

    reg.get_mut("warden").unwrap().visible = false;
    assert_eq!(reg.visible_for("p1").len(), 0);

    reg.get_mut("warden").unwrap().visible = true;
    reg.get_mut("warden").unwrap().remove_target("p1");
    assert_eq!(reg.visible_for("p1").len(), 0);
    assert_eq!(reg.visible_for("p2").len(), 1);

    reg.remove("warden").unwrap();
    assert!(reg.remove("warden").is_err());
}

#[test]
fn title_fade_stay_fadeout_and_actionbar_by_ticks() {
    let mut state = TitleState::new();
    assert_eq!(state.phase(), TitlePhase::Hidden);
    assert_eq!(state.opacity(), 0.0);

    state.set_times(TitleTimes {
        fade_in_ticks: 10,
        stay_ticks: 20,
        fade_out_ticks: 10,
    });
    state.set_subtitle("Wave 1");
    state.show_title("Start");
    state.show_actionbar("Ready", DEFAULT_ACTIONBAR_TICKS);

    assert_eq!(state.phase(), TitlePhase::FadeIn);
    assert_eq!(state.opacity(), 0.0);

    state.tick(5);
    assert_eq!(state.phase(), TitlePhase::FadeIn);
    assert!((state.opacity() - 0.5).abs() < 1e-6);

    state.tick(5);
    assert_eq!(state.phase(), TitlePhase::Stay);
    assert!((state.opacity() - 1.0).abs() < 1e-6);

    state.tick(20);
    assert_eq!(state.phase(), TitlePhase::FadeOut);
    assert!((state.opacity() - 1.0).abs() < 1e-6);

    state.tick(5);
    assert_eq!(state.phase(), TitlePhase::FadeOut);
    assert!((state.opacity() - 0.5).abs() < 1e-6);

    // 主标题结束但动作栏仍剩余 20 刻。
    state.tick(5);
    assert_eq!(state.phase(), TitlePhase::Hidden);
    assert_eq!(state.title(), None);
    assert_eq!(state.subtitle(), None);
    assert_eq!(state.actionbar(), Some("Ready"));
    assert_eq!(state.actionbar_remaining_ticks(), 20);

    state.tick(20);
    assert_eq!(state.actionbar(), None);
    assert_eq!(state.actionbar_remaining_ticks(), 0);
}

#[test]
fn title_zero_duration_clear_reset_and_saturating_ticks() {
    let mut state = TitleState::new();
    state.set_times(TitleTimes {
        fade_in_ticks: 0,
        stay_ticks: 0,
        fade_out_ticks: 0,
    });
    state.show_title("Instant");
    assert_eq!(state.phase(), TitlePhase::Hidden);
    assert_eq!(state.title(), None);

    state.show_actionbar("Ignored", 0);
    assert_eq!(state.actionbar(), None);

    state.set_times(TitleTimes {
        fade_in_ticks: 0,
        stay_ticks: 5,
        fade_out_ticks: 5,
    });
    state.show_title("NoFadeIn");
    assert_eq!(state.phase(), TitlePhase::Stay);
    assert!((state.opacity() - 1.0).abs() < 1e-6);

    // clear 保留自定义 times；reset 恢复默认 times。
    state.clear();
    assert_eq!(state.title(), None);
    assert_eq!(state.times().stay_ticks, 5);
    state.reset();
    assert_eq!(state.times(), TitleTimes::default());

    // 极大刻数推进不溢出、正常收尾。
    state.show_title("HugeTick");
    state.show_actionbar("Bar", 10);
    state.tick(u64::MAX);
    assert_eq!(state.phase(), TitlePhase::Hidden);
    assert_eq!(state.actionbar(), None);
}
