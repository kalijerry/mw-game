//! #3575 载具各向异性装甲材料描述符、注册表仲裁与偏心冲量力矩验收测试。
use mw_physics::{
    ArmorMaterialDef, ForceQueue, ForceRequest, MaterialId, PhysicsError, PhysicsRegistry,
    PhysicsRegistryBuilder, TargetTable, FIXED_DT, MAX_PLASTIC_DENT_RATIO,
};

fn mat(id: &str) -> MaterialId {
    MaterialId(id.to_owned())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn eccentric_impulse_produces_right_handed_torque_and_preserves_point() {
    let mut auth = TargetTable::new();
    auth.register(7, 2.0, None).unwrap();

    let mut q = ForceQueue::new();
    let req = ForceRequest::Impulse {
        target_id: 7,
        caller_pack: "ballistics".into(),
        op_seq: 1,
        at_local: Some([0.0, 0.0, 2.0]),
        impulse_local: [0.0, 10.0, 0.0],
    };
    assert!(q.submit(0, 0, req.clone(), &auth).unwrap());
    assert!(
        !q.submit(0, 1, req, &auth).unwrap(),
        "重发不得叠加冲量或力矩"
    );

    // 另一笔质心冲量不应产生力矩。
    let center = ForceRequest::Impulse {
        target_id: 7,
        caller_pack: "ballistics".into(),
        op_seq: 2,
        at_local: None,
        impulse_local: [4.0, 0.0, 0.0],
    };
    assert!(q.submit(0, 2, center, &auth).unwrap());

    let out = q.settle_interval(0.0, FIXED_DT, &auth).unwrap();
    assert_eq!(out.len(), 1);
    let s = &out[0];
    assert!(close(s.impulse_local[0], 4.0) && close(s.impulse_local[1], 10.0));
    assert!(close(s.delta_vel_local[0], 2.0) && close(s.delta_vel_local[1], 5.0));
    // 右手系 r × J = (0, 0, 2) × (0, 10, 0) = (-20, 0, 0)。
    assert!(close(s.torque_local[0], -20.0));
    assert!(close(s.torque_local[1], 0.0));
    assert!(close(s.torque_local[2], 0.0));
    assert_eq!(s.applied_impulses.len(), 2);
    assert_eq!(s.applied_impulses[0].at_local, Some([0.0, 0.0, 2.0]));
    assert!(close(s.applied_impulses[0].torque_local[0], -20.0));
    assert_eq!(s.applied_impulses[1].at_local, None);
    assert_eq!(s.applied_impulses[1].torque_local, [0.0; 3]);
    assert_eq!(
        s.applied_ops,
        vec![("ballistics".into(), 1), ("ballistics".into(), 2)]
    );
}

#[test]
fn eccentric_continuous_force_torque_matches_across_splits_and_stale_rejects() {
    let mut auth = TargetTable::new();
    auth.register(12, 4.0, None).unwrap();

    for steps in [60_u64, 10, 2] {
        let mut q = ForceQueue::new();
        let req = ForceRequest::Force {
            target_id: 12,
            caller_pack: "propulsion".into(),
            op_seq: 5,
            start_ms: 0,
            expires_at_ms: 500,
            at_local: Some([3.0, 0.0, 0.0]),
            force_local: [0.0, 0.0, 8.0],
        };
        assert!(q.submit(0, 0, req.clone(), &auth).unwrap());
        assert!(!q.submit(0, 0, req, &auth).unwrap());

        let mut total_torque = [0.0_f64; 3];
        let mut total_imp = [0.0_f64; 3];
        for i in 0..steps {
            let t0 = (i as f64) * 0.5 / (steps as f64);
            let t1 = ((i + 1) as f64) * 0.5 / (steps as f64);
            for s in q.settle_interval(t0, t1, &auth).unwrap() {
                for k in 0..3 {
                    total_imp[k] += s.impulse_local[k];
                    total_torque[k] += s.torque_local[k];
                }
                assert_eq!(s.applied_impulses[0].at_local, Some([3.0, 0.0, 0.0]));
            }
        }
        // J_z = 8 * 0.5 = 4; r × J = (3, 0, 0) × (0, 0, 4) = (0, -12, 0)。
        assert!(close(total_imp[2], 4.0));
        assert!(close(total_torque[0], 0.0));
        assert!(close(total_torque[1], -12.0));
        assert!(close(total_torque[2], 0.0));
        assert!(q.settle_interval(0.5, 1.0, &auth).unwrap().is_empty());
    }

    let mut q = ForceQueue::new();
    q.submit(
        20,
        0,
        ForceRequest::Impulse {
            target_id: 12,
            caller_pack: "ballistics".into(),
            op_seq: 9,
            at_local: Some([1.0, 0.0, 0.0]),
            impulse_local: [0.0, 5.0, 0.0],
        },
        &auth,
    )
    .unwrap();
    auth.set_alive(12, false);
    let rejected = q.settle_interval(0.0, 0.1, &auth).unwrap();
    assert_eq!(rejected[0].torque_local, [0.0; 3]);
    assert!(rejected[0].applied_impulses.is_empty());
    assert_eq!(rejected[0].rejected.len(), 1);
}

#[test]
fn settlement_order_is_deterministic_for_eccentric_impulses() {
    let mut auth = TargetTable::new();
    auth.register(3, 1.0, None).unwrap();

    let mut q = ForceQueue::new();
    let add = |q: &mut ForceQueue, t: u64, ord: u64, seq: u64, at: [f32; 3]| {
        q.submit(
            t,
            ord,
            ForceRequest::Impulse {
                target_id: 3,
                caller_pack: "p".into(),
                op_seq: seq,
                at_local: Some(at),
                impulse_local: [0.0, 1.0, 0.0],
            },
            &auth,
        )
        .unwrap();
    };
    add(&mut q, 10, 2, 7, [2.0, 0.0, 0.0]);
    add(&mut q, 5, 1, 9, [1.0, 0.0, 0.0]);
    add(&mut q, 10, 1, 3, [3.0, 0.0, 0.0]);

    let out = q.settle_interval(0.0, 0.05, &auth).unwrap();
    let seqs: Vec<u64> = out[0].applied_impulses.iter().map(|a| a.op_seq).collect();
    assert_eq!(seqs, vec![9, 3, 7]);
    // Σ (r × J)_z = 1*1 + 3*1 + 2*1 = 6。
    assert!(close(out[0].torque_local[2], 6.0));
}

#[test]
fn armor_material_validation_rejects_invalid_values() {
    let base = ArmorMaterialDef::baseline_steel();
    base.validate().unwrap();

    let mutates: [fn(&mut ArmorMaterialDef); 18] = [
        |d| d.along_stiffness_scale = f32::NAN,
        |d| d.across_stiffness_scale = f32::INFINITY,
        |d| d.along_toughness_scale = 0.0,
        |d| d.across_toughness_scale = -0.5,
        |d| d.yield_threshold = 0.0,
        |d| d.seam_efficiency = 0.0,
        |d| d.seam_efficiency = -0.1,
        |d| d.seam_efficiency = 1.01,
        |d| d.seam_efficiency = f32::NAN,
        |d| d.ricochet_cos_threshold = -0.01,
        |d| d.ricochet_cos_threshold = 1.01,
        |d| d.ricochet_restitution = -0.01,
        |d| d.ricochet_restitution = 1.05,
        |d| d.spall_factor = -0.1,
        |d| d.max_plastic_dent = -0.01,
        |d| d.max_plastic_dent = MAX_PLASTIC_DENT_RATIO + 0.01,
        |d| d.hardening_slope = -0.05,
        |d| d.hardening_slope = f32::NEG_INFINITY,
    ];
    for mutate in mutates {
        let mut def = base;
        mutate(&mut def);
        assert!(matches!(def.validate(), Err(PhysicsError::InvalidValue(_))));
        let mut b = PhysicsRegistryBuilder::with_defaults();
        assert!(matches!(
            b.register_armor_material(mat("demo:bad_armor"), def, "demo"),
            Err(PhysicsError::InvalidValue(_))
        ));
    }

    // 边界合法值：eta = 1.0、脆性无凹陷/无层裂/无硬化。
    let edge = ArmorMaterialDef {
        seam_efficiency: 1.0,
        ricochet_cos_threshold: 0.0,
        ricochet_restitution: 1.0,
        spall_factor: 0.0,
        max_plastic_dent: MAX_PLASTIC_DENT_RATIO,
        hardening_slope: 0.0,
        ..base
    };
    edge.validate().unwrap();
}

#[test]
fn armor_material_defaults_and_freeze_conflict_arbitration() {
    let reg = PhysicsRegistry::with_defaults();
    let steel = reg.armor_material(&mat("base:iron_block")).unwrap();
    let wood = reg.armor_material(&mat("base:planks")).unwrap();
    let rolled = reg.armor_material(&mat("base:rolled_armor")).unwrap();
    assert!(rolled.yield_threshold > steel.yield_threshold);
    assert!(steel.yield_threshold > wood.yield_threshold);
    let keys: Vec<&str> = reg.armor_materials().map(|(k, _)| k.as_str()).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);

    let first = ArmorMaterialDef::baseline_steel();
    let second = ArmorMaterialDef {
        seam_efficiency: 0.88,
        yield_threshold: 1.4,
        ..first
    };

    let mut conflict = PhysicsRegistryBuilder::with_defaults();
    conflict
        .register_armor_material(mat("demo:hull_plate"), first, "pack_a")
        .unwrap();
    conflict
        .register_armor_material(mat("demo:hull_plate"), second, "pack_b")
        .unwrap();
    assert!(matches!(
        conflict.freeze(),
        Err(PhysicsError::ConflictingPairOverride { a, b, first, second })
            if a == "demo:hull_plate"
                && b == "armor_material"
                && first == "pack_a"
                && second == "pack_b"
    ));

    // 传递依赖同样允许覆盖并确定性胜出。
    let mut ordered = PhysicsRegistryBuilder::with_defaults();
    ordered.with_pack_deps("pack_mid", ["pack_a".to_owned()]);
    ordered.with_pack_deps("pack_b", ["pack_mid".to_owned()]);
    ordered
        .register_armor_material(mat("demo:hull_plate"), first, "pack_a")
        .unwrap();
    ordered
        .register_armor_material(mat("demo:hull_plate"), second, "pack_b")
        .unwrap();
    let frozen = ordered.freeze().unwrap();
    let got = frozen.armor_material(&mat("demo:hull_plate")).unwrap();
    assert!((got.seam_efficiency - 0.88).abs() < 1e-6);
    assert!((got.yield_threshold - 1.4).abs() < 1e-6);
}
