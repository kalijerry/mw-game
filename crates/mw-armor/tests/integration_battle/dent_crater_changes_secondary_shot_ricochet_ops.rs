//! 从 `integration_battle` 拆出：`dent_crater_changes_secondary_shot_ricochet`、`field_repair_arrests_tear_and_guards_zero_efficiency`、`deterministic_120hz_replay_matches_field_by_field`。

use super::*;

#[test]
fn dent_crater_changes_secondary_shot_ricochet() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(5, 3), &b).unwrap();
    let c = ctx([0, 0, 0], [2.5, 0.5, 1.5]);
    let dy = -0.22_f32;
    let dx = (1.0 - dy * dy).sqrt();
    let glancing = ap(
        [3.5 - dx * 2.0, 1.0 - dy * 2.0, 1.5],
        [dx, dy, 0.0],
        2.0,
        3.0,
    );

    let mut intact = ArmorState::new();
    let ri = ArmorSolver::step(c, &mut intact, &topo, &[glancing], &b, &t);
    assert!(matches!(
        ri.events[0],
        ArmorEvent::BallisticHit { ricochet: true, .. }
    ));

    let mut dented = ArmorState::new();
    let crater = ap([2.5, 3.0, 1.5], [0.0, -1.0, 0.0], 10.0, 1.5);
    let _ = ArmorSolver::step(c, &mut dented, &topo, &[crater], &b, &t);
    assert!(dented.normal_offset([3, 0, 1]).is_some());

    let rs = ArmorSolver::step(c, &mut dented, &topo, &[glancing], &b, &t);
    assert!(matches!(
        rs.events[0],
        ArmorEvent::BallisticHit {
            cell: [3, 0, 1],
            ricochet: false,
            penetrated: true,
            ..
        }
    ));
}

#[test]
fn field_repair_arrests_tear_and_guards_zero_efficiency() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(5, 2), &b).unwrap();
    let c = ctx([0, 0, 0], [2.5, 0.5, 1.0]);
    let mut s = ArmorState::new();
    let _ = repair_apply_patch(SeamId(2), AnchorId(7), &mut s);
    s.enqueue_unzip(SeamId(0));
    let r = ArmorSolver::step(c, &mut s, &topo, &[], &b, &t);
    assert!(r.events.iter().any(|e| matches!(
        e,
        ArmorEvent::CrackArrested {
            seam_id: SeamId(2),
            ..
        }
    )));
    assert!(!s.is_seam_severed(SeamId(2)));

    // rev-3656 防护：eta_repair = 0.0 的焊缝受力时不得变成“不可损伤”。
    let _ = repair_seam_weld(SeamId(0), 0.0, &mut s, &t);
    let hit = ap([0.5, 3.0, 0.5], [0.0, -1.0, 0.0], 2.0, 1.0);
    let _ = ArmorSolver::step(c, &mut s, &topo, &[hit], &b, &t);
    assert!(s.is_seam_severed(SeamId(0)));

    let before = s.dent_q([0, 0, 0]).unsigned_abs();
    assert!(before > 0 && repair_hammer_dent([0, 0, 0], &mut s, &t).is_some());
    assert!(s.dent_q([0, 0, 0]).unsigned_abs() < before);
}

#[test]
fn deterministic_120hz_replay_matches_field_by_field() {
    let b = ArmorBudgetConfig {
        max_seams_severed_per_step: 2,
        ..Default::default()
    };
    let t = ArmorTuning::default();
    let mut cells = panel(8, 3);
    cells.push(steel([5, 1, 0], StripAxis::Z));
    cells.push(steel([5, 1, 1], StripAxis::Z));
    let topo = compile_topology(&cells, &b).unwrap();
    let c = ctx([0, 0, 0], [4.0, 0.5, 1.5]);
    let run = || {
        let (mut s, mut reps) = (ArmorState::new(), Vec::new());
        for tick in 0..40 {
            let hits = match tick {
                0 => vec![ap([1.5, 3.0, 0.5], [0.0, -1.0, 0.0], 6.0, 2.0)],
                5 => vec![he([2.5, 3.0, 1.5], 7.0, 1.5)],
                10 => {
                    let _ = repair_hammer_dent([1, 0, 0], &mut s, &t);
                    vec![]
                }
                _ => vec![],
            };
            reps.push(ArmorSolver::step(c, &mut s, &topo, &hits, &b, &t));
        }
        (s, reps)
    };
    assert_eq!(run(), run());
}
