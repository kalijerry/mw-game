//! Pure-CPU wiring checks for `mw-trials`: catalog lookup, entry commands,
//! `Tour` state transitions, reset/return pads, and 64-bit coordinate bounds.

use mw_trials::{all, build, categories, find, Step, Tour, GROUPS, MAP_ID};
use mw_world::Coord;
use mw_worldgen::FLAT_SURFACE;
use std::path::Path;
use std::time::Duration;

fn hub_ground(x: f64, z: f64) -> [f64; 3] {
    [x, FLAT_SURFACE as f64 + 1.05, z]
}

fn parse_tp(commands: &[String]) -> Option<[f64; 3]> {
    let line = commands.iter().find(|c| c.starts_with("/tp "))?;
    let mut parts = line.split_whitespace().skip(1);
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    let z = parts.next()?.parse().ok()?;
    Some([x, y, z])
}

#[test]
fn find_and_catalog_wiring_are_deterministic_and_consistent() {
    let first: Vec<&'static str> = all().map(|t| t.id).collect();
    let second: Vec<&'static str> = all().map(|t| t.id).collect();
    assert_eq!(first, second);
    assert!(!first.is_empty());

    for trial in all() {
        let hit = find(trial.id).expect("every cataloged trial must be found");
        assert_eq!(hit.id, trial.id);
        assert!(hit.look.0.is_finite() && hit.look.1.is_finite());
        for (item, count) in hit.items {
            assert!(!item.is_empty(), "empty item id in {}", hit.id);
            assert!(*count > 0, "zero item count in {}", hit.id);
        }
    }

    assert!(find("").is_none());
    assert!(find("does_not_exist").is_none());
    assert!(find("GRAND").is_none());

    let map = find(MAP_ID).expect("grand map must exist");
    assert!(GROUPS
        .iter()
        .any(|g| g.trials.iter().any(|t| t.id == map.id)));

    let all_cats: Vec<&'static str> = categories().map(|g| g.id).collect();
    let menu_cats: Vec<&'static str> = GROUPS.iter().map(|g| g.id).collect();
    assert!(all_cats.ends_with(&menu_cats));
}

#[test]
fn trial_feature_flags_and_view_metadata_match_contracts() {
    for trial in all() {
        assert_eq!(trial.chain_mining(), trial.id == "chain_mine");
        match trial.vertical_view() {
            Some(radius) => {
                assert_eq!(trial.id, "sky_towers");
                assert!(radius > 0);
            }
            None => assert_ne!(trial.id, "sky_towers"),
        }
        if let Some(view) = trial.view() {
            assert!(view.eye.iter().all(|v| v.is_finite()));
            assert!(!view.weather.is_empty());
            assert!(!trial.sweeps(), "vista {} should not sweep", trial.id);
        }
    }
}

#[test]
fn entry_commands_match_mode_items_weather_and_hunger_rules() {
    for trial in all() {
        let cmds = trial.commands();
        assert_eq!(cmds, trial.commands(), "commands must be deterministic");

        let expected_mode = if trial.creative {
            "/gamemode creative"
        } else {
            "/gamemode survival"
        };
        assert_eq!(cmds.first().map(String::as_str), Some(expected_mode));

        let has_fly = cmds.iter().any(|c| c == "/fly on");
        assert_eq!(has_fly, trial.creative || trial.flying, "{}", trial.id);

        let gives: Vec<&str> = cmds
            .iter()
            .filter(|c| c.starts_with("/give "))
            .map(String::as_str)
            .collect();
        let expected_gives: Vec<String> = trial
            .items
            .iter()
            .map(|(item, count)| format!("/give {item} {count}"))
            .collect();
        assert_eq!(
            gives,
            expected_gives
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );

        let has_hunger = cmds.iter().any(|c| c == "/hunger");
        assert_eq!(
            has_hunger,
            matches!(trial.id, "crops" | "kitchen"),
            "{}",
            trial.id
        );

        let tp = parse_tp(&cmds).expect("every trial must emit valid /tp coordinates");
        assert!(tp.iter().all(|v| v.is_finite()), "{}", trial.id);

        if let Some(view) = trial.view() {
            assert!(cmds.iter().any(|c| c == "/time freeze on"));
            assert!(cmds
                .iter()
                .any(|c| c == &format!("/time set {}", view.hours)));
            assert!(cmds
                .iter()
                .any(|c| c == &format!("/weather {}", view.weather)));
            assert!((tp[1] - (f64::from(view.eye[1]) - 1.62)).abs() < 1e-3);
        } else {
            assert!(cmds.iter().any(|c| c == "/time set 10"));
        }
    }
}

#[test]
fn tour_dwell_arming_forget_and_reset_pad_transitions() {
    let mut tour = Tour::default();
    let away = hub_ground(0.5, 0.5);
    let hub_signs: Vec<_> = tour.signs(hub_ground(0.5, -20.0)).collect();
    assert!(!hub_signs.is_empty());

    let first_pad = hub_signs
        .iter()
        .find(|s| !s.again)
        .expect("hub must contain a destination pad");
    let first_pos = [first_pad.at[0], first_pad.at[1] - 0.9, first_pad.at[2]];
    let target_id = first_pad.to.id;

    // Starts unarmed: standing on a pad before stepping away must stay Away.
    assert!(matches!(
        tour.step(first_pos, Duration::from_secs(2)),
        Step::Away
    ));
    assert!(matches!(
        tour.step(away, Duration::from_millis(1)),
        Step::Away
    ));

    // Stepping off before 1000ms resets dwell accumulation.
    assert!(matches!(
        tour.step(first_pos, Duration::from_millis(600)),
        Step::Waiting(_)
    ));
    assert!(matches!(
        tour.step(away, Duration::from_millis(1)),
        Step::Away
    ));
    assert!(
        matches!(tour.step(first_pos, Duration::from_millis(999)), Step::Waiting(t) if t.id == target_id)
    );

    let Step::Go(first_trip) = tour.step(first_pos, Duration::from_millis(1)) else {
        panic!("expected Go at exact 1000ms dwell");
    };
    assert_eq!(first_trip.to.id, target_id);
    assert!(first_trip.raise);

    // Re-arm and verify second trip skips raise, then forget restores raise.
    assert!(matches!(
        tour.step(away, Duration::from_millis(1)),
        Step::Away
    ));
    let Step::Go(repeat_trip) = tour.step(first_pos, Duration::from_secs(1)) else {
        panic!("expected repeat Go");
    };
    assert!(!repeat_trip.raise);

    tour.forget(target_id);
    assert!(matches!(
        tour.step(away, Duration::from_millis(1)),
        Step::Away
    ));
    let Step::Go(rebuilt_trip) = tour.step(first_pos, Duration::from_secs(1)) else {
        panic!("expected rebuilt Go after forget");
    };
    assert!(rebuilt_trip.raise);
    assert_eq!(
        rebuilt_trip
            .commands
            .iter()
            .filter(|c| c.starts_with("/give "))
            .count(),
        rebuilt_trip.to.items.len()
    );
}

#[test]
fn tour_return_and_reset_pads_for_naval_zone() {
    let mut tour = Tour::new();
    let away = hub_ground(0.5, 0.5);
    let naval_hub = tour
        .signs(hub_ground(0.5, -20.0))
        .find(|s| s.to.id == "naval" && !s.again)
        .expect("naval pad must exist in hub");
    let naval_pad_pos = [naval_hub.at[0], naval_hub.at[1] - 0.9, naval_hub.at[2]];

    assert!(matches!(
        tour.step(away, Duration::from_millis(1)),
        Step::Away
    ));
    let Step::Go(trip) = tour.step(naval_pad_pos, Duration::from_secs(1)) else {
        panic!("expected Go to naval");
    };
    let arrival = parse_tp(&trip.commands).expect("naval trip must emit /tp");

    // Return-to-hub pad sits at the zone arrival point.
    assert!(matches!(
        tour.step(away, Duration::from_millis(1)),
        Step::Away
    ));
    let Step::Go(back) = tour.step(arrival, Duration::from_secs(1)) else {
        panic!("expected return-to-hub Go from naval arrival");
    };
    assert_eq!(back.to.id, MAP_ID);
    assert!(!back.raise);

    // Reset pad emits Resetting while dwelling and prepends /clear on Go.
    let reset_sign = tour
        .signs(arrival)
        .find(|s| s.to.id == "naval" && s.again)
        .expect("naval reset pad must be visible near arrival");
    let reset_pos = [reset_sign.at[0], reset_sign.at[1] - 0.9, reset_sign.at[2]];

    assert!(matches!(
        tour.step(away, Duration::from_millis(1)),
        Step::Away
    ));
    assert!(
        matches!(tour.step(reset_pos, Duration::from_millis(500)), Step::Resetting(t) if t.id == "naval")
    );
    let Step::Go(reset_trip) = tour.step(reset_pos, Duration::from_millis(500)) else {
        panic!("expected reset Go");
    };
    assert_eq!(reset_trip.to.id, "naval");
    assert!(reset_trip.raise);
    assert_eq!(
        reset_trip.commands.first().map(String::as_str),
        Some("/clear")
    );
}

#[test]
fn tour_signs_and_steps_handle_high_64bit_coordinates_without_panic() {
    let mut tour = Tour::new();
    let far: Coord = 1_i64 << 40;
    let far_pos = [far as f64, FLAT_SURFACE as f64 + 1.05, (-far) as f64];

    assert_eq!(tour.signs(far_pos).count(), 0);
    assert!(matches!(
        tour.step(far_pos, Duration::from_secs(1)),
        Step::Away
    ));

    let neg_far: Coord = -(1_i64 << 42);
    let neg_pos = [neg_far as f64, 0.0, far as f64];
    assert_eq!(tour.signs(neg_pos).count(), 0);
    assert!(matches!(
        tour.step(neg_pos, Duration::from_secs(1)),
        Step::Away
    ));
}

#[test]
fn build_rejects_unknown_trial_id_before_touching_filesystem() {
    let err = build("definitely_missing_trial", Path::new("unused-trial-dir"))
        .expect_err("unknown trial id must return Err");
    assert!(err.contains("definitely_missing_trial"), "{err}");
}
