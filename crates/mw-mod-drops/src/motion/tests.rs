//! `motion` 的测试。

use super::*;

#[test]
fn an_empty_sim_range_freezes_the_overworld_but_not_attached_spaces() {
    let gate = SimGate::default();
    gate.set_active(Some(BTreeSet::new()));
    let mut s = DropsSystem::empty();
    s.set_sim_gate(gate);
    let deck = DropLocation::in_space("base:overworld", 1);
    let outside = s
        .spawn_in(
            DropLocation::overworld(),
            [0.5, 5.0, 0.5],
            [0.0; 3],
            0,
            1,
            1.0,
        )
        .unwrap();
    let aboard = s
        .spawn_in(deck, [471.5, 5.0, 0.5], [0.0; 3], 0, 1, 1.0)
        .unwrap();
    s.motion(0, 2000);
    assert_eq!(s.drops.get(outside).unwrap().delay, 1.0);
    assert_eq!(s.drops.get(aboard).unwrap().delay, 0.0);
}

#[test]
fn active_space_set_gates_attached_spaces_without_affecting_active_ones() {
    let active_deck = DropLocation::in_space("base:overworld", 1);
    let frozen_deck = DropLocation::in_space("base:overworld", 2);
    let gate = SimGate::new();
    gate.set_active_all(
        Some(BTreeSet::new()),
        Some(BTreeSet::from([active_deck.clone()])),
    );
    assert_eq!(
        gate.active_spaces(),
        Some(BTreeSet::from([active_deck.clone()]))
    );
    let mut s = DropsSystem::empty();
    s.set_sim_gate(gate.clone());
    let active_id = s
        .spawn_in(active_deck, [471.5, 5.0, 0.5], [0.0; 3], 0, 1, 1.0)
        .unwrap();
    let frozen_a = s
        .spawn_in(frozen_deck.clone(), [0.5, 5.0, 0.5], [0.0; 3], 0, 1, 1.0)
        .unwrap();
    let frozen_b = s
        .spawn_in(frozen_deck, [0.5, 5.0, 0.5], [0.0; 3], 0, 2, 1.0)
        .unwrap();
    s.motion(0, 2000);

    let a = s.drops.get(active_id).unwrap();
    assert_eq!(a.delay, 0.0);
    assert!(a.age > 0.0);
    let fa = s.drops.get(frozen_a).unwrap();
    let fb = s.drops.get(frozen_b).unwrap();
    assert_eq!(fa.delay, 1.0);
    assert_eq!(fa.age, 0.0);
    assert_eq!(fa.pos, [0.5, 5.0, 0.5]);
    assert_eq!(fa.count, 1);
    assert_eq!(fb.count, 2);

    // 放宽附着空间门控为 `None` 后，原冻结空间恢复推进与合并。
    gate.set_active_spaces(None);
    s.motion(2000, 4000);
    let resumed = s
        .drops
        .get(frozen_a)
        .or_else(|| s.drops.get(frozen_b))
        .unwrap();
    assert_eq!(resumed.delay, 0.0);
    assert!(resumed.age > 0.0);
}

#[test]
fn non_default_outer_frame_uses_chunk_gate_not_space_gate() {
    let gate = SimGate::new();
    let other = DropLocation::with_frame("base:other", None, "base:world");
    gate.set_active_all(Some(BTreeSet::from([[0, 0, 0]])), Some(BTreeSet::new()));
    let mut s = DropsSystem::empty();
    s.set_sim_gate(gate);
    let near = s
        .spawn_in(other.clone(), [2.5, 5.0, 2.5], [0.0; 3], 0, 1, 1.0)
        .unwrap();
    let far = s
        .spawn_in(other, [64.5, 5.0, 2.5], [0.0; 3], 0, 1, 1.0)
        .unwrap();
    s.motion(0, 2000);
    assert_eq!(s.drops.get(near).unwrap().delay, 0.0);
    assert_eq!(s.drops.get(far).unwrap().delay, 1.0);
}
