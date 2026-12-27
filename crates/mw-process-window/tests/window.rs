use mw_process_window::{Card, Goal, Hint, Library, Settings, Window, AXES, DIAL_MAX};
use mw_yield::grade;

/// 照量测提示一格一格调。
fn tune(window: Window) -> (Settings, u32) {
    let mut settings = Settings([10; 3]);
    let mut trials = 1;
    while let Some(hint) = window.trial(settings).hint {
        let (axis, step) = match hint {
            Hint::Raise(a) => (a, 1i8),
            Hint::Lower(a) => (a, -1),
        };
        let i = AXES.iter().position(|&a| a == axis).unwrap();
        settings.0[i] = settings.0[i].checked_add_signed(step).unwrap();
        trials += 1;
        assert!(trials <= 64, "跟着提示调不到中心");
    }
    (settings, trials)
}

#[test]
fn following_the_hints_reaches_the_centre() {
    for recipe in ["deposit_polysilicon", "grow_silicon", "reduce_titanium"] {
        let window = Window::of(recipe);
        assert!(window.0.iter().all(|&v| v > 0 && v < DIAL_MAX));
        let (settings, _) = tune(window);
        assert_eq!(window.trial(settings).score, 100);
    }
    assert_ne!(Window::of("grow_silicon"), Window::of("reduce_titanium"));
}

#[test]
fn closer_settings_waste_less_and_bad_ones_cannot_be_kept() {
    let window = Window([10, 10, 10]);
    let good = |temperature: u8, takt: u8| {
        let card = Card::fix(window, Settings([temperature, takt, 10]), Goal::Speed)?;
        grade(64, &[card.effect().yield_reading]).map(|b| b.good)
    };
    assert_eq!(good(10, 10), Some(64));
    assert_eq!(good(14, 10), Some(56));
    assert_eq!(good(18, 10), Some(48));
    assert_eq!(good(20, 11), None);
}

#[test]
fn each_goal_wins_only_its_own_side() {
    let window = Window([10, 10, 10]);
    let near = Settings([13, 10, 10]);
    let card = |goal| Card::fix(window, near, goal).unwrap().effect();
    let (speed, power, material) = (card(Goal::Speed), card(Goal::Power), card(Goal::Material));
    assert!(speed.time_permille < 1000 && speed.energy_permille > 1000);
    assert!(power.energy_permille < 1000 && power.time_permille > 1000);
    let good = |e: mw_process_window::Effect| grade(64, &[e.yield_reading]).unwrap().good;
    assert!(good(material) > good(speed));
}

#[test]
fn a_stored_card_shortens_the_changeover() {
    let mut library = Library::default();
    assert_eq!(library.changeover_ms("grow_silicon", 8_000), 8_000);
    let window = Window::of("grow_silicon");
    let card = Card::fix(window, Settings(window.0), Goal::Power).unwrap();
    assert_eq!(library.store("grow_silicon", card), None);
    assert_eq!(library.changeover_ms("grow_silicon", 8_000), 2_000);
}
