//! Pure-CPU integration tests for `mw-blastfx` public wiring.

use glam::{DVec3, I64Vec3, Vec3};
use mw_blastfx::{Blast, Dice, Pile, Shared, Show, Stage, ID};

const FINEST_CELL: f32 = 0.25;
const WIDEST_CELL: f32 = 3.0;
const LINGER_SECONDS: f32 = 14.0;
const FAR_COORD: i64 = 99_999_997_952;

fn flat_ground(p: I64Vec3) -> bool {
    p.y < 60
}

fn blast_at(x: i64, y: i64, z: i64, charges: f32) -> Blast {
    Blast {
        at: DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5),
        charges,
    }
}

fn pile_at(x: i64, y: i64, z: i64, charges: f32) -> Pile {
    Pile {
        middle: DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5),
        charges,
    }
}

fn assert_sway_finite(stage: &Stage) {
    let sway = stage.sway();
    assert!(sway[0].is_finite() && sway[1].is_finite(), "sway={sway:?}");
}

#[test]
fn id_and_default_stage_are_idle() {
    assert_eq!(ID, "blast");

    let mut stage = Stage::default();
    assert_eq!(stage.cell(), FINEST_CELL);
    assert_eq!(stage.sway(), [0.0, 0.0]);
    assert!(!Show::default().any());

    let empty_show = stage.frame(1.0 / 60.0, &[], Vec3::X, &flat_ground);
    assert!(!empty_show.any());
    assert_eq!(stage.cell(), FINEST_CELL);
    assert_eq!(stage.sway(), [0.0, 0.0]);

    // Empty blast slices must be a complete no-op.
    stage.explode(&[], pile_at(0, 60, 0, 100.0), &flat_ground);
    let after_empty = stage.frame(1.0 / 60.0, &[], Vec3::Z, &flat_ground);
    assert!(!after_empty.any());
    assert_eq!(stage.cell(), FINEST_CELL);
    assert_eq!(stage.sway(), [0.0, 0.0]);
}

#[test]
fn dice_is_deterministic_and_bounded() {
    let mut a = Dice::new(42);
    let mut b = Dice::new(42);
    let mut c = Dice::new(43);
    let mut differs = false;

    for _ in 0..64 {
        let ua = a.unit();
        let ub = b.unit();
        let uc = c.unit();
        assert_eq!(ua.to_bits(), ub.to_bits());
        assert!((0.0..1.0).contains(&ua), "unit out of range: {ua}");
        if ua.to_bits() != uc.to_bits() {
            differs = true;
        }

        let sa = a.span(-3.5, 7.25);
        let sb = b.span(-3.5, 7.25);
        assert_eq!(sa.to_bits(), sb.to_bits());
        assert!((-3.5..=7.25).contains(&sa), "span out of range: {sa}");
        assert_eq!(a.span(2.0, 2.0), 2.0);
        assert_eq!(b.span(2.0, 2.0), 2.0);
        let _ = c.span(-3.5, 7.25);
        let _ = c.span(2.0, 2.0);

        let wa = a.way();
        let wb = b.way();
        assert_eq!(wa.x.to_bits(), wb.x.to_bits());
        assert_eq!(wa.y.to_bits(), wb.y.to_bits());
        assert_eq!(wa.z.to_bits(), wb.z.to_bits());
        assert!(
            (wa.length() - 1.0).abs() < 1e-5,
            "way not unit length: {wa:?}"
        );
        let _ = c.way();
    }
    assert!(differs, "distinct seeds should diverge");
}

#[test]
fn stage_and_shared_are_deterministic_for_identical_inputs() {
    let run_once = || {
        let mut stage = Stage::default();
        let shared = Shared::default();
        let fuses = [
            (I64Vec3::new(FAR_COORD, 61, -FAR_COORD), 0.25),
            (I64Vec3::new(FAR_COORD + 2, 61, -FAR_COORD - 1), 0.75),
        ];
        let mut trace = Vec::new();
        trace.push(format!(
            "{:?}",
            stage.frame(1.0 / 60.0, &fuses, Vec3::new(1.0, -0.2, 0.4), &flat_ground)
        ));

        stage.explode(
            &[
                blast_at(FAR_COORD, 60, -FAR_COORD, 4.0),
                blast_at(FAR_COORD + 3, 60, -FAR_COORD + 2, 2.0),
            ],
            pile_at(FAR_COORD + 1, 60, -FAR_COORD + 1, 12.0),
            &flat_ground,
        );
        for _ in 0..8 {
            let show = stage.frame(1.0 / 60.0, &fuses, Vec3::new(0.0, 0.0, 1.0), &flat_ground);
            assert!(show.any());
            shared.put(show.clone());
            trace.push(format!("{show:?}"));
            trace.push(format!("{:?}", stage.sway()));
            trace.push(format!("{:?}", stage.cell()));
        }
        trace
    };

    assert_eq!(run_once(), run_once());
}

#[test]
fn high_64bit_coord_blasts_and_fuses_clear_after_linger() {
    let mut stage = Stage::default();
    let far_fuse = [(I64Vec3::new(FAR_COORD, 60, -FAR_COORD), 0.5)];
    let fuse_show = stage.frame(1.0 / 60.0, &far_fuse, Vec3::NEG_Z, &flat_ground);
    assert!(fuse_show.any());
    assert_eq!(stage.sway(), [0.0, 0.0]);

    // Clearing fuses before any explosion returns immediately to idle.
    let cleared = stage.frame(1.0 / 60.0, &[], Vec3::NEG_Z, &flat_ground);
    assert!(!cleared.any());

    stage.explode(
        &[blast_at(-FAR_COORD, 60, FAR_COORD, 1.0)],
        pile_at(-FAR_COORD, 60, FAR_COORD, 1.0),
        &flat_ground,
    );
    let active = stage.frame(1.0 / 60.0, &[], Vec3::X, &flat_ground);
    assert!(active.any());
    assert_sway_finite(&stage);

    // A distant second blast at another 64-bit coordinate restarts cleanly.
    stage.explode(
        &[blast_at(-FAR_COORD + 2_000, 60, FAR_COORD - 2_000, 1.0)],
        pile_at(-FAR_COORD + 2_000, 60, FAR_COORD - 2_000, 1.0),
        &flat_ground,
    );
    let moved = stage.frame(1.0 / 60.0, &[], Vec3::X, &flat_ground);
    assert!(moved.any());
    assert_eq!(stage.cell(), FINEST_CELL);
    assert_sway_finite(&stage);

    // Advance past linger duration; everything should clear back to idle.
    let steps = ((LINGER_SECONDS + 0.5) * 60.0) as u32;
    let mut last = Show::default();
    for _ in 0..steps {
        last = stage.frame(1.0 / 60.0, &[], Vec3::X, &flat_ground);
    }
    assert!(!last.any());
    assert_eq!(stage.cell(), FINEST_CELL);
    assert_sway_finite(&stage);
}

#[test]
fn cell_scales_with_pile_size_and_clamps_bounds() {
    let cell_for_pile = |charges: f32| {
        let mut stage = Stage::default();
        stage.explode(
            &[blast_at(0, 60, 0, charges.clamp(1.0, 10.0))],
            pile_at(0, 60, 0, charges),
            &flat_ground,
        );
        stage.cell()
    };

    let zero = cell_for_pile(0.0);
    let neg = cell_for_pile(-50.0);
    let one = cell_for_pile(1.0);
    let medium = cell_for_pile(1_000.0);
    let huge = cell_for_pile(1e9);

    assert_eq!(zero, FINEST_CELL);
    assert_eq!(neg, FINEST_CELL);
    assert_eq!(one, FINEST_CELL);
    assert!(medium > one && medium < WIDEST_CELL, "medium={medium}");
    assert_eq!(huge, WIDEST_CELL);
}

#[test]
fn shared_put_and_edge_dt_with_many_fuses_stay_stable() {
    let mut stage = Stage::default();
    let shared = Shared::default();
    let fuses: Vec<(I64Vec3, f32)> = (0..8_i64)
        .map(|i| (I64Vec3::new(FAR_COORD + i, 60, i), (i as f32) / 8.0))
        .collect();

    stage.explode(
        &[blast_at(FAR_COORD, 60, 0, 1.0)],
        pile_at(FAR_COORD, 60, 0, 1.0),
        &flat_ground,
    );

    // Zero dt and large dt must never produce NaN or lose active state unexpectedly.
    let zero_dt = stage.frame(0.0, &fuses, Vec3::ZERO, &flat_ground);
    assert!(zero_dt.any());
    assert_sway_finite(&stage);
    shared.put(zero_dt);

    let small_dt = stage.frame(1.0 / 60.0, &fuses, Vec3::Y, &flat_ground);
    assert!(small_dt.any());
    shared.put(small_dt);

    let big_dt = stage.frame(2.0, &fuses, Vec3::NEG_X, &flat_ground);
    assert!(big_dt.any());
    assert_sway_finite(&stage);
    shared.put(big_dt);

    // Shared clone points to the same state and accepts a fresh post-linger frame.
    let shared_clone = shared.clone();
    let after = stage.frame(LINGER_SECONDS + 1.0, &[], Vec3::X, &flat_ground);
    assert!(!after.any());
    shared_clone.put(after);
    assert_sway_finite(&stage);
}
