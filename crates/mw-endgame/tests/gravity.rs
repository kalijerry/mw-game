//! 引力压机：约束强度、逐段升压、断场失稳和停机复位。

use mw_endgame::gravity::*;

const HELD: Field = Field {
    strength: 4,
    buffered: false,
    powered: true,
};
const DARK: Field = Field {
    powered: false,
    ..HELD
};

fn pressing(grade: Grade) -> Press {
    let mut p = Press {
        grade,
        ..Press::default()
    };
    p.fit_ring(grade);
    assert!(p.start(4));
    p
}

/// 以 `step` 毫秒一次推进 `total` 毫秒，收集发生的事。
fn run(p: &mut Press, total: u64, step: u64, field: Field) -> Vec<Outcome> {
    let mut out = Vec::new();
    let mut gone = 0;
    while gone < total {
        let mut left = step.min(total - gone);
        gone += left;
        while left > 0 {
            let (rest, event) = p.advance(left, field);
            out.extend(event);
            left = rest;
        }
    }
    out
}

#[test]
fn anchors_only_count_in_matching_pairs() {
    assert_eq!(strength([[1, 0], [1, 1], [0, 0], [0, 0]], 0), 1);
    assert_eq!(strength([[2, 1], [2, 2], [1, 1], [1, 1]], 0), 5);
    assert_eq!(strength([[1, 1]; 4], 1), 3, "旁边一台压机减一");
    assert_eq!(strength([[1, 1]; 4], 9), 0);
    for [a, b] in ANCHOR_PAIRS {
        assert_eq!([a[0] + b[0], a[1] + b[1], a[2] + b[2]], [0; 3]);
    }
}

#[test]
fn presses_disturb_each_other_only_when_close_even_far_from_the_origin() {
    let far = 100_000_000_000;
    assert!(interferes([far, 4, -far], [far + 8, 4, -far - 8]));
    assert!(!interferes([far, 4, -far], [far + 9, 4, -far]));
    assert!(!interferes([0; 3], [0; 3]));
}

#[test]
fn demand_climbs_stage_by_stage_and_the_batch_takes_ten_stages() {
    let mut p = pressing(Grade::Two);
    assert_eq!(p.demand(), 120);
    assert!(run(&mut p, 54_000, 1_000, HELD).is_empty());
    assert_eq!(p.demand(), 1_200);
    assert_eq!(run(&mut p, 6_000, 1_000, HELD), [Outcome::Made(Grade::Two)]);
    assert_eq!((p.phase, p.made, p.demand()), (Phase::Idle, 1, 0));
    assert_eq!(p.ring.unwrap().life, RING_LIFE - 1);
}

#[test]
fn the_result_does_not_depend_on_how_time_is_cut() {
    let end = |step| {
        let mut p = pressing(Grade::Three);
        run(&mut p, 50_000, step, HELD);
        run(&mut p, 2_000, step, DARK);
        run(&mut p, 20_000, step, HELD);
        p
    };
    assert_eq!(end(1), end(77));
    assert_eq!(end(1), end(70_000));
}

#[test]
fn a_short_dip_only_pauses_but_a_long_one_collapses_and_returns_the_charge() {
    let mut p = pressing(Grade::One);
    assert!(run(&mut p, STRAIN_MS - 1, 500, DARK).is_empty());
    assert!(run(&mut p, 2_000, 500, HELD).is_empty());
    assert_eq!(p.strain_ms, STRAIN_MS - 2_001, "供上电后应变慢慢退");
    let lost = run(&mut p, STRAIN_MS, 500, DARK);
    assert_eq!(lost, [Outcome::Collapsed(Grade::One)]);
    assert_eq!(p.ring.unwrap().life, RING_LIFE - COLLAPSE_WEAR);
    assert!(!p.start(4), "泄压时不开工");
}

#[test]
fn a_field_buffer_rides_through_a_long_dip() {
    let mut p = pressing(Grade::One);
    let dark = Field {
        buffered: true,
        ..DARK
    };
    assert!(run(&mut p, STRAIN_BUFFERED_MS - 1, 1_000, dark).is_empty());
    assert_eq!(run(&mut p, 1, 1, dark), [Outcome::Collapsed(Grade::One)]);
}

#[test]
fn losing_an_anchor_strains_the_field_like_losing_power() {
    let mut p = pressing(Grade::Three);
    let weak = Field {
        strength: 3,
        ..HELD
    };
    assert_eq!(
        run(&mut p, STRAIN_MS, 1_000, weak),
        [Outcome::Collapsed(Grade::Three)]
    );
}

#[test]
fn three_collapses_in_a_row_halt_until_reset_and_a_good_batch_clears_the_count() {
    let mut p = pressing(Grade::One);
    for n in 1..=COLLAPSE_LIMIT {
        assert!(!p.reset(), "没停机时不能复位");
        run(&mut p, STRAIN_MS, 1_000, DARK);
        assert_eq!(p.collapses, n);
        run(&mut p, VENT_MS, 1_000, HELD);
        p.fit_ring(Grade::One);
        assert_eq!(p.start(4), n < COLLAPSE_LIMIT);
    }
    assert_eq!(p.phase, Phase::Halted);
    assert!(p.reset() && p.start(4));
    run(&mut p, STRAIN_MS, 1_000, DARK);
    run(&mut p, VENT_MS, 1_000, HELD);
    assert!(p.start(4));
    run(&mut p, 30_000, 1_000, HELD);
    assert_eq!(p.collapses, 0);
}

#[test]
fn a_ring_presses_its_own_grade_and_below_until_worn_out() {
    let mut p = Press::default();
    p.fit_ring(Grade::Two);
    for _ in 0..RING_LIFE {
        assert!(p.start(1));
        run(&mut p, 30_000, 1_000, HELD);
    }
    assert!(p.ring.is_none() && p.wants_ring() && !p.start(4));
    p.fit_ring(Grade::One);
    p.grade = Grade::Two;
    assert!(p.wants_ring() && !p.start(4));
}

#[test]
fn a_weak_field_never_starts_and_bad_saves_are_refused() {
    let mut p = Press::default();
    p.fit_ring(Grade::One);
    assert!(!p.start(0));
    assert_eq!(p.phase, Phase::Idle);
    p.phase = Phase::Pressing {
        grade: Grade::One,
        stage: STAGES,
        at_ms: 0,
    };
    assert!(p.check().is_err());
    assert!(pressing(Grade::Two).check().is_ok());
}
