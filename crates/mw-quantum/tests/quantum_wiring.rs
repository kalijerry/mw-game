//! Cross-module wiring integration tests for `mw-quantum`.
//!
//! Covers invariants spanning `rig`, `job`, and `runner` not exercised by
//! `rules.rs`, with all expected values derived independently by hand.

use mw_quantum::{
    plan, Block, Distance, Event, Machine, Plan, Rig, Runner, Task, CALIBRATE_EVERY,
    CALIBRATE_SECS, HEAT_CAP, PAIRS_PER_MOUNT, PHYSICAL_PER_PAIR, TAPES_PER_JOB,
};

fn general_full() -> Rig {
    Rig {
        stages: 4,
        mounts: 4,
        pairs: 8,
        muxed: 8,
        helium: 4,
        cold: 1_000,
        powered: true,
        ..Rig::default()
    }
}

fn plain_rig() -> Rig {
    Rig {
        pairs: 5,
        lines: 10,
        muxed: 0,
        ..general_full()
    }
}

fn special_full() -> Rig {
    Rig {
        machine: Machine::Special,
        stages: 2,
        mounts: 1,
        odds: 4,
        helium: 2,
        cold: 1_000,
        powered: true,
        ..Rig::default()
    }
}

fn run_schedule(r: &mut Runner, rig: impl Fn(u64) -> Rig, secs: u64) -> Vec<(u64, Event)> {
    (1..=secs)
        .filter_map(|s| Some((s, r.second(&rig(s), 9)?)))
        .collect()
}

#[test]
fn rig_built_error_precedence_and_special_stages() {
    for machine in [Machine::General, Machine::Special] {
        let need = machine.stages();
        let r0 = Rig {
            machine,
            ..Rig::default()
        };
        let r1 = Rig { stages: need, ..r0 };
        let r2 = Rig { mounts: 1, ..r1 };
        let r3 = Rig { helium: need, ..r2 };
        let cases = [
            (r0, Block::Stages),
            (r1, Block::Mount),
            (r2, Block::Helium),
            (r3, Block::Cooling),
        ];
        for (rig, err) in cases {
            assert_eq!(plan(&rig, Task::Ratio, Distance::Three), Err(err));
        }
    }
}

#[test]
fn rig_state_caps_pairs_cold_and_over_shielding() {
    let full = general_full();
    let capped = Rig {
        mounts: 1,
        pairs: 5,
        ..full
    };
    let s = capped.state().unwrap();
    assert_eq!(s.physical, PAIRS_PER_MOUNT * PHYSICAL_PER_PAIR);
    assert_eq!(s.heat, PAIRS_PER_MOUNT * 10 + 8 * 35);
    let over_cold = Rig {
        cold: 1_500,
        ..full
    };
    assert_eq!(over_cold.state().unwrap().cap, HEAT_CAP);
    let tiny_cold = Rig {
        cold: 1,
        ..tiny_rig()
    };
    assert_eq!(tiny_cold.state(), Err(Block::Warm));
    let shielded = Rig {
        noisy: 2,
        shields: 10,
        ..full
    };
    let e = shielded.state().unwrap().error;
    assert_eq!((shielded.noise(), e), (0, 3_000));
}

fn tiny_rig() -> Rig {
    Rig {
        mounts: 1,
        pairs: 1,
        lines: 1,
        muxed: 0,
        ..general_full()
    }
}

#[test]
fn rig_state_thermal_exact_boundary_and_load_floor() {
    // cold=375 => cap = 400*375/1000 = 150, so exact limit is heat = 300.
    let at_limit = Rig {
        mounts: 3,
        pairs: 6,
        lines: 8,
        muxed: 0,
        cold: 375,
        ..general_full()
    };
    let s = at_limit.state().unwrap();
    assert_eq!((s.heat, s.cap, s.error), (300, 150, 12_000));
    let (over, cool) = (
        Rig {
            mounts: 4,
            pairs: 7,
            ..at_limit
        },
        Rig {
            cold: 1_000,
            ..at_limit
        },
    );
    assert_eq!(over.state(), Err(Block::Warm));
    assert_eq!(cool.state().unwrap().error, 3_000);
}

#[test]
fn distance_logical_error_crossover_and_bounds() {
    assert_eq!(Distance::ALL.map(Distance::physical), [18, 50, 98]);
    for d in Distance::ALL {
        assert_eq!(d.logical_error(0), 0);
        assert_eq!(d.logical_error(10_000), 100_000);
        assert_eq!(d.logical_error(500_000), 1_000_000);
    }
}

#[test]
fn plan_rejects_too_few_physical_qubits() {
    let tiny = tiny_rig();
    assert_eq!(tiny.state().unwrap().physical, 50);
    let ok = plan(&tiny, Task::Route, Distance::Five).unwrap();
    assert_eq!((ok.logical, ok.pieces), (1, 8));
    assert_eq!(
        plan(&tiny, Task::Route, Distance::Seven),
        Err(Block::TooFew)
    );
}

#[test]
fn special_plan_clamps_chips_and_applies_noise_and_cold() {
    let p = |r: Rig| plan(&r, Task::Ratio, Distance::Three);
    let base = Plan {
        secs: 360,
        logical: 0,
        pieces: 1,
        tries: 1_000,
    };
    let s = special_full();
    assert_eq!(p(s), Ok(base));
    assert_eq!(p(Rig { odds: 9, ..s }), Ok(base));
    assert_eq!(p(Rig { odds: 0, ..s }), Err(Block::Chips));
    let noisy = Plan {
        secs: 540,
        tries: 1_500,
        ..base
    };
    assert_eq!(p(Rig { noisy: 1, ..s }), Ok(noisy));
    assert_eq!(p(Rig { cold: 500, ..s }).unwrap().secs, 720);
    assert_eq!(p(Rig { cold: 1_500, ..s }).unwrap().secs, 360);
}

#[test]
fn runner_noisy_calibration_takes_double_and_finishes_without_tape() {
    let noisy = Rig {
        noisy: 1,
        ..general_full()
    };
    let mut r = Runner::default();
    assert_eq!(
        (r.second(&noisy, 1), r.calibrating),
        (None, CALIBRATE_SECS * 2)
    );
    let done_at =
        (2..=CALIBRATE_SECS * 2 + 5).find(|_| r.second(&noisy, 0) == Some(Event::Calibrated));
    assert_eq!(
        (done_at, r.steady),
        (Some(1 + CALIBRATE_SECS * 2), CALIBRATE_EVERY)
    );
    assert_eq!(r.wait(&noisy, 0), Some(Block::Tape));
    assert!(!r.wants_power(&noisy, 0));
}

fn runner_with_steady(steady: u64) -> Runner {
    Runner {
        steady,
        ..Runner::default()
    }
}

#[test]
fn runner_recalibrates_only_between_jobs_when_steady_expires() {
    let mut r = runner_with_steady(5);
    let log = run_schedule(&mut r, |_| plain_rig(), 200);
    assert_eq!(log[0], (1, Event::Started(Task::Ratio)));
    assert_eq!(log[1], (148, Event::Done(Task::Ratio)));
    assert_eq!(log[2], (149 + CALIBRATE_SECS, Event::Calibrated));
    assert_eq!(log[3], (150 + CALIBRATE_SECS, Event::Started(Task::Ratio)));
    assert_eq!(r.made, 1);
}

#[test]
fn runner_in_flight_job_ignores_zero_tapes_and_new_selection() {
    let rig = general_full();
    let mut r = runner_with_steady(CALIBRATE_EVERY);
    assert_eq!(r.second(&rig, 1), Some(Event::Started(Task::Ratio)));
    let left = r.left;
    assert_eq!(r.wait(&rig, 0), None);
    assert!(r.wants_power(&rig, 0));
    assert!(!r.set_distance(Distance::Three) && r.set_distance(Distance::Five));
    assert!(r.set_task(Machine::General, Task::Route));
    assert_eq!(r.second(&rig, 0), None);
    assert_eq!((r.left, r.running), (left - 1, Some(Task::Ratio)));
    assert_eq!(r.task, Task::Route);
}

#[test]
fn runner_special_locks_while_running_and_after_done() {
    let rig = special_full();
    let mut r = Runner::default();
    assert!(!r.locked(Machine::Special));
    assert!(r.set_task(Machine::Special, Task::Route));
    assert!(!r.set_task(Machine::Special, Task::Route));
    let log = run_schedule(&mut r, |_| rig, 1_000);
    let started = log.iter().filter(|e| matches!(e.1, Event::Started(_)));
    let done = log.iter().filter(|e| matches!(e.1, Event::Done(_))).count();
    assert!(started.count() >= 1 && done == 1);
    assert_eq!(r.made, u64::try_from(done).unwrap());
    assert!(r.locked(Machine::Special));
    assert!(!r.set_task(Machine::Special, Task::Ratio));
    assert_eq!(TAPES_PER_JOB, 1);
}

#[test]
fn runner_pause_and_resume_on_thermal_and_noise_degradation() {
    let plain = plain_rig();
    let first_done = |f: &dyn Fn(u64) -> Rig, secs| {
        let log = run_schedule(&mut Runner::default(), f, secs);
        log.into_iter()
            .find(|e| matches!(e.1, Event::Done(_)))
            .unwrap()
            .0
    };
    let base_done = first_done(&|_| plain, 250);
    let degraded = |s: u64| {
        if (50..70).contains(&s) {
            Rig { cold: 300, ..plain }
        } else if (90..105).contains(&s) {
            Rig { noisy: 4, ..plain }
        } else {
            plain
        }
    };
    assert_eq!(first_done(&degraded, 300), base_done + 20 + 15);
}

#[test]
fn runner_is_deterministic_across_identical_runs() {
    let schedule = |s: u64| Rig {
        powered: !(40..52).contains(&s),
        noisy: u64::from((100..110).contains(&s)),
        ..general_full()
    };
    let (mut a, mut b) = (Runner::default(), Runner::default());
    assert_eq!(
        run_schedule(&mut a, schedule, 500),
        run_schedule(&mut b, schedule, 500)
    );
    assert_eq!(a, b);
}
