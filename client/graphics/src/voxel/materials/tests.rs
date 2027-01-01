use super::{channels::family, State};

#[test]
fn rain_half_lives_follow_time_and_pause() {
    let mut state = State::default();
    let mut wet = 0.;
    state.frame(true, 0., &mut wet);
    state.rain = 1.;
    state.frame(true, 8., &mut wet);
    assert_eq!(wet, 0.5);
    state.frame(true, 8., &mut wet);
    assert_eq!(wet, 0.5);
    state.rain = 0.;
    for second in 9..=68 {
        state.frame(true, second as f32, &mut wet);
    }
    assert!((wet - 0.25).abs() < 1e-5);
    let mut legacy = 0.4;
    assert_eq!(state.frame(false, 80., &mut legacy), ([0.; 4], [0.; 4]));
    assert_eq!(legacy, 0.4);
    state.frame(true, 90., &mut legacy);
    assert_eq!(legacy, 0.4);
}

#[test]
fn classification_is_by_word_and_excludes_nonmetal_tools() {
    for name in ["item/iron_pickaxe", "steel_rail", "armor_plate"] {
        assert_eq!(family(name), 1);
    }
    for name in [
        "item/wooden_pickaxe",
        "stone_axe",
        "blade_axe_flint",
        "leather_armor",
        "cotton",
        "pine",
    ] {
        assert_eq!(family(name), 0);
    }
    assert_eq!(family("item/bronze_pick"), 3);
    assert_eq!(family("snow"), 2);
    assert_eq!(family("thin_crystal"), 2);
}
