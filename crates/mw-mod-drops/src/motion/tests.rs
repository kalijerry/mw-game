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

#[test]
fn zero_substeps_preserve_previous_bounce_pulse() {
    let mut s = DropsSystem::empty();
    let id = s
        .spawn_in(
            DropLocation::overworld(),
            [0.5, 4.0, 0.5],
            [0.0, -18.0, 0.0],
            1,
            1,
            0.0,
        )
        .unwrap();
    // 推进至高速撞地弹跳的调度步（50 ms）。
    let mut saw_bounce = false;
    for t in (0..600).step_by(50) {
        s.motion(t, t + 50);
        let st = s.drops.motion_state(id);
        if st.flags & mw_drops::FLAG_BOUNCED != 0 {
            let speed = st.impact_speed;
            // 同一个 120 Hz 格点内（steps == 0），必须保留上一调度步的回弹脉冲。
            s.motion(t + 50, t + 52);
            let kept = s.drops.motion_state(id);
            assert_ne!(kept.flags & mw_drops::FLAG_BOUNCED, 0);
            assert_eq!(kept.impact_speed, speed);
            saw_bounce = true;
            break;
        }
    }
    assert!(saw_bounce, "应观测到至少一次弹性回弹脉冲");
}

#[test]
fn field_material_overrides_apply_to_overworld_and_attached_spaces() {
    struct BouncyField {
        surface: &'static str,
        restitution: f32,
    }
    impl Field for BouncyField {
        fn solid(&self, cell: [Coord; 3]) -> bool {
            cell[1] < 0
        }
        fn wet(&self, _cell: [Coord; 3]) -> bool {
            false
        }
        fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
            [0.0; 2]
        }
        fn material_id(&self, _cell: [Coord; 3]) -> mw_drops::MaterialId {
            mw_drops::MaterialId(self.surface.to_owned())
        }
        fn material_overrides(&self) -> Vec<mw_drops::MaterialPairOverride> {
            vec![mw_drops::MaterialPairOverride {
                pair: (
                    mw_drops::MaterialId("base:drop".to_owned()),
                    mw_drops::MaterialId(self.surface.to_owned()),
                ),
                effective: mw_drops::MaterialDef {
                    static_friction: 0.9,
                    kinetic_friction: 0.75,
                    restitution: self.restitution,
                },
                source_pack: "test".to_owned(),
            }]
        }
    }
    struct SpaceRes;
    impl crate::SpaceResolver for SpaceRes {
        fn resolve(&self, _loc: &DropLocation, _now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
            let field = Arc::new(BouncyField {
                surface: "test:pad",
                restitution: 0.75,
            });
            let env = DropEnv::vacuum(mw_drops::FrameSample::stationary(0, [0.0, -20.0, 0.0]));
            Some((field, env))
        }
    }

    let mut s = DropsSystem::empty();
    s.set_field(Arc::new(BouncyField {
        surface: "base:plain",
        restitution: 0.8,
    }));
    s.set_space_resolver(Arc::new(SpaceRes));
    let ow = s
        .spawn_in(
            DropLocation::overworld(),
            [0.5, 0.5, 0.5],
            [0.0, -10.0, 0.0],
            1,
            1,
            0.0,
        )
        .unwrap();
    let sp = s
        .spawn_in(
            DropLocation::in_space("base:overworld", 7),
            [0.5, 0.5, 0.5],
            [0.0, -10.0, 0.0],
            1,
            1,
            0.0,
        )
        .unwrap();
    s.motion(0, 50);
    assert!(s.drops.get(ow).unwrap().vel[1] > 6.5);
    assert!(s.drops.get(sp).unwrap().vel[1] > 6.0);
}
