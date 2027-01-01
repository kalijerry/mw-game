//! Cross-module wiring integration tests for `mw-process-window`.

use mw_process_window::{
    connected, Axis, Card, Goal, Hint, Library, Settings, Window, AXES, CARD_SCORE, DIAL_MAX,
    UNTUNED,
};
use mw_yield::grade;
use std::collections::BTreeSet;

fn near4(at: (i64, i64)) -> [(i64, i64); 4] {
    [
        (at.0 - 1, at.1),
        (at.0 + 1, at.1),
        (at.0, at.1 - 1),
        (at.0, at.1 + 1),
    ]
}

fn any_adjacent_reached(at: (i64, i64), reached: &BTreeSet<(i64, i64)>) -> bool {
    near4(at).into_iter().any(|cell| reached.contains(&cell))
}

fn tune_step_by_step(window: Window, start: Settings) -> Settings {
    let mut current = start;
    for _ in 0..=64 {
        let Some(hint) = window.trial(current).hint else {
            return current;
        };
        let (axis, delta) = match hint {
            Hint::Raise(axis) => (axis, 1i8),
            Hint::Lower(axis) => (axis, -1i8),
        };
        let idx = AXES.iter().position(|&item| item == axis).unwrap();
        let next = current.0[idx].checked_add_signed(delta).unwrap();
        current.0[idx] = next.min(DIAL_MAX);
    }
    panic!("hint loop did not converge within 64 steps");
}

#[test]
fn window_of_is_deterministic_and_within_interior_bounds() {
    for key in ["", "alloy_bake", "crystal_etch", "精馏_工段_01"] {
        let first = Window::of(key);
        let second = Window::of(key);
        assert_eq!(first, second);
        assert!(first.0.iter().all(|&v| (4..=16).contains(&v)));
        assert!(first.0.iter().all(|&v| v > 0 && v < DIAL_MAX));
    }
}

#[test]
fn trial_clamps_high_settings_saturates_score_and_breaks_ties_in_axis_order() {
    let window = Window([10, 10, 10]);

    let at_max = window.trial(Settings([DIAL_MAX, 10, 10]));
    let over_max = window.trial(Settings([DIAL_MAX + 5, 10, 10]));
    let extreme = window.trial(Settings([u8::MAX, 10, 10]));
    assert_eq!(at_max, over_max);
    assert_eq!(at_max, extreme);
    assert_eq!(at_max.score, 50);
    assert_eq!(at_max.hint, Some(Hint::Lower(Axis::Temperature)));

    // Equal gap across all three axes picks Temperature first, then Takt, then Feed.
    assert_eq!(
        window.trial(Settings([13, 13, 13])).hint,
        Some(Hint::Lower(Axis::Temperature))
    );
    assert_eq!(
        window.trial(Settings([10, 7, 13])).hint,
        Some(Hint::Raise(Axis::Takt))
    );
    assert_eq!(
        window.trial(Settings([10, 10, 7])).hint,
        Some(Hint::Raise(Axis::Feed))
    );

    // Total gap 30 -> 100 - 150 saturates to 0 without underflow.
    let worst = window.trial(Settings([0, 0, 0]));
    assert_eq!(worst.score, 0);
    assert_eq!(worst.hint, Some(Hint::Raise(Axis::Temperature)));
}

#[test]
fn card_fix_respects_threshold_and_goal_tradeoffs() {
    let window = Window([10, 10, 10]);
    let at_threshold = Settings([20, 10, 10]); // gap 10 -> score 50
    let below_threshold = Settings([20, 11, 10]); // gap 11 -> score 45

    for goal in [Goal::Speed, Goal::Power, Goal::Material] {
        assert!(Card::fix(window, below_threshold, goal).is_none());
        let card = Card::fix(window, at_threshold, goal).unwrap();
        assert_eq!(card.score, CARD_SCORE);
        let eff = card.effect();
        assert_eq!(eff.time_permille, 1000);
        assert_eq!(eff.energy_permille, 1000);
        let expected_value = if goal == Goal::Material { 60 } else { 50 };
        assert_eq!(eff.yield_reading.value, expected_value);
        assert_eq!(grade(64, &[eff.yield_reading]).unwrap().good, 48);
    }

    // Score 80: Material bonus (+10) crosses the 90 tier for full yield.
    let near = Settings([14, 10, 10]); // gap 4 -> score 80
    let speed = Card::fix(window, near, Goal::Speed).unwrap().effect();
    let power = Card::fix(window, near, Goal::Power).unwrap().effect();
    let material = Card::fix(window, near, Goal::Material).unwrap().effect();
    assert_eq!(grade(64, &[speed.yield_reading]).unwrap().good, 56);
    assert_eq!(grade(64, &[power.yield_reading]).unwrap().good, 56);
    assert_eq!(grade(64, &[material.yield_reading]).unwrap().good, 64);

    // Perfect score (margin 50): check exact endpoints and yield clamp at 100.
    let perfect_speed = Card::fix(window, Settings(window.0), Goal::Speed)
        .unwrap()
        .effect();
    let perfect_power = Card::fix(window, Settings(window.0), Goal::Power)
        .unwrap()
        .effect();
    let perfect_material = Card::fix(window, Settings(window.0), Goal::Material)
        .unwrap()
        .effect();
    assert_eq!(
        (perfect_speed.time_permille, perfect_speed.energy_permille),
        (700, 1100)
    );
    assert_eq!(
        (perfect_power.time_permille, perfect_power.energy_permille),
        (1100, 700)
    );
    assert_eq!(
        (
            perfect_material.time_permille,
            perfect_material.energy_permille
        ),
        (1100, 1000)
    );
    assert_eq!(perfect_material.yield_reading.value, 100);

    // UNTUNED reading matches a score-70 non-material card.
    let untuned_good = grade(64, &[UNTUNED]).unwrap().good;
    let s70 = Card::fix(window, Settings([16, 10, 10]), Goal::Speed)
        .unwrap()
        .effect();
    assert_eq!(grade(64, &[s70.yield_reading]).unwrap().good, untuned_good);
}

#[test]
fn card_effect_clamps_synthetic_extreme_scores() {
    let low = Card {
        settings: Settings([0, 0, 0]),
        goal: Goal::Speed,
        score: 0,
    };
    assert_eq!(low.effect().time_permille, 1000);
    assert_eq!(low.effect().energy_permille, 1000);
    assert_eq!(low.effect().yield_reading.value, 0);

    let high = Card {
        settings: Settings([10, 10, 10]),
        goal: Goal::Material,
        score: 200,
    };
    assert_eq!(high.effect().time_permille, 1100);
    assert_eq!(high.effect().energy_permille, 1000);
    assert_eq!(high.effect().yield_reading.value, 100);
}

#[test]
fn library_store_replace_iter_order_changeover_and_clone_isolation() {
    let mut lib = Library::default();
    let wa = Window::of("alpha_melt");
    let wb = Window::of("beta_sinter");
    let ca_v1 = Card::fix(wa, Settings(wa.0), Goal::Speed).unwrap();
    let ca_v2 = Card::fix(wa, Settings(wa.0), Goal::Power).unwrap();
    let cb = Card::fix(wb, Settings(wb.0), Goal::Material).unwrap();

    assert_eq!(lib.store("beta_sinter", cb), None);
    assert_eq!(lib.store("alpha_melt", ca_v1), None);
    assert_eq!(lib.store("alpha_melt", ca_v2), Some(ca_v1));

    let keys: Vec<&str> = lib.iter().map(|(key, _)| key).collect();
    assert_eq!(keys, vec!["alpha_melt", "beta_sinter"]);
    assert_eq!(lib.card("alpha_melt"), Some(&ca_v2));
    assert_eq!(lib.card("missing"), None);

    assert_eq!(lib.changeover_ms("alpha_melt", 10_000), 2_500);
    assert_eq!(lib.changeover_ms("alpha_melt", 7), 1);
    assert_eq!(lib.changeover_ms("alpha_melt", 0), 0);
    assert_eq!(lib.changeover_ms("missing", 10_000), 10_000);

    let snapshot = lib.clone();
    lib.store("gamma_press", cb);
    assert!(snapshot.card("gamma_press").is_none());
    assert!(lib.card("gamma_press").is_some());
}

#[test]
fn connected_handles_cycles_branches_multiple_libraries_and_64bit_coords() {
    let bx: i64 = 10_000_000_000;
    let by: i64 = -20_000_000_000;

    let lib_a = (bx, by);
    let lib_b = (bx + 10, by); // isolated library with no lines
    let libraries = BTreeSet::from([lib_a, lib_b]);

    // Branch + closed 2x2 cycle attached to lib_a, plus a disconnected island.
    let connected_lines = [
        (bx + 1, by),
        (bx + 2, by),
        (bx + 2, by + 1),
        (bx + 1, by + 1),
        (bx, by + 1),
    ];
    let island = [(bx + 5, by + 5), (bx + 6, by + 5)];
    let mut lines = BTreeSet::from(connected_lines);
    lines.extend(island);

    let reached = connected(&libraries, &lines, near4);
    assert!(reached.contains(&lib_a));
    assert!(reached.contains(&lib_b));
    for cell in connected_lines {
        assert!(reached.contains(&cell));
    }
    for cell in island {
        assert!(!reached.contains(&cell));
    }

    // Overlapping cell present in both libraries and lines produces no extra nodes.
    let overlap_libs = BTreeSet::from([lib_a]);
    let overlap_lines = BTreeSet::from([lib_a, (bx + 1, by)]);
    assert_eq!(
        connected(&overlap_libs, &overlap_lines, near4),
        BTreeSet::from([lib_a, (bx + 1, by)])
    );

    // Empty inputs and libraries without lines.
    assert!(connected::<(i64, i64), _>(&BTreeSet::new(), &BTreeSet::new(), near4).is_empty());
    assert_eq!(connected(&libraries, &BTreeSet::new(), near4), libraries);
}

#[test]
fn tuning_determinism_and_network_dispatch_wire_end_to_end() {
    let recipe = "press_ceramic";
    let window = Window::of(recipe);

    // Converging from two different starting points produces the exact same Card & Effect.
    let from_low = tune_step_by_step(window, Settings([0, 0, 0]));
    let from_high = tune_step_by_step(window, Settings([DIAL_MAX, DIAL_MAX, DIAL_MAX]));
    let card_a = Card::fix(window, from_low, Goal::Speed).unwrap();
    let card_b = Card::fix(window, from_high, Goal::Speed).unwrap();
    assert_eq!(card_a, card_b);
    assert_eq!(card_a.score, 100);

    let mut lib = Library::default();
    lib.store(recipe, card_a);

    let origin: i64 = 5_000_000_000;
    let libraries = BTreeSet::from([(origin, 0_i64)]);
    let lines = BTreeSet::from([(origin + 1, 0), (origin + 2, 0), (origin + 9, 0)]);
    let reached = connected(&libraries, &lines, near4);

    let linked_machine = (origin + 2, 1);
    let isolated_machine = (origin + 9, 1);
    let dispatch = |machine: (i64, i64)| {
        if any_adjacent_reached(machine, &reached) {
            let eff = lib.card(recipe).unwrap().effect();
            (
                grade(64, &[eff.yield_reading]).unwrap().good,
                lib.changeover_ms(recipe, 8_000),
            )
        } else {
            (grade(64, &[UNTUNED]).unwrap().good, 8_000)
        }
    };

    assert_eq!(dispatch(linked_machine), (64, 2_000));
    assert_eq!(dispatch(isolated_machine), (56, 8_000));
}
