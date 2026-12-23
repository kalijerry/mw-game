//! `mw-physics` 材质族默认密度表、参数校验与冻结期覆盖仲裁测试。
use mw_physics::{
    BlockPhysicsDef, MaterialFamily, PhysicsError, PhysicsRegistry, PhysicsRegistryBuilder,
};

#[test]
fn family_defaults_match_adr_0013_reference_table() {
    let expected = [
        (MaterialFamily::Air, 0.0, 0.0, false),
        (MaterialFamily::Cloth, 0.40, 0.10, true),
        (MaterialFamily::Wood, 0.55, 1.0, true),
        (MaterialFamily::Composite, 2.70, 1.0, true),
        (MaterialFamily::Glass, 2.50, 1.0, true),
        (MaterialFamily::Stone, 2.40, 1.0, true),
        (MaterialFamily::Metal, 7.80, 1.0, true),
        (MaterialFamily::HeavyMetal, 8.90, 1.0, true),
        (MaterialFamily::Ballast, 11.30, 1.0, true),
        (MaterialFamily::Fluid, 1.00, 1.0, false),
    ];
    for (family, density, vol_frac, watertight) in expected {
        let def = BlockPhysicsDef::for_family(family);
        assert_eq!(def.family, family);
        assert!((def.density - density).abs() < 1e-6, "{family:?}");
        assert!((def.volume_fraction - vol_frac).abs() < 1e-6, "{family:?}");
        assert_eq!(def.watertight, watertight, "{family:?}");
        def.validate().unwrap();
    }
    let cloth = BlockPhysicsDef::for_family(MaterialFamily::Cloth);
    assert!((cloth.effective_mass() - 0.04).abs() < 1e-6);

    let reg = PhysicsRegistry::with_defaults();
    let iron = reg.block_physics("base:iron_block").unwrap();
    let stone = reg.block_physics("base:stone").unwrap();
    let planks = reg.block_physics("base:planks").unwrap();
    let env = reg.block_physics("base:vehicle_envelope").unwrap();
    assert!(iron.effective_mass() > stone.effective_mass());
    assert!(stone.effective_mass() > planks.effective_mass());
    assert!(planks.effective_mass() > env.effective_mass());
}

#[test]
fn invalid_block_physics_values_are_rejected() {
    let base = BlockPhysicsDef::for_family(MaterialFamily::Metal);
    let cases = [
        BlockPhysicsDef {
            density: -1.0,
            ..base
        },
        BlockPhysicsDef {
            density: f32::NAN,
            ..base
        },
        BlockPhysicsDef {
            density: f32::INFINITY,
            ..base
        },
        BlockPhysicsDef {
            volume_fraction: -0.01,
            ..base
        },
        BlockPhysicsDef {
            volume_fraction: 1.01,
            ..base
        },
        BlockPhysicsDef {
            volume_fraction: f32::NAN,
            ..base
        },
        BlockPhysicsDef {
            drag_coeff: -0.1,
            ..base
        },
        BlockPhysicsDef {
            drag_coeff: f32::INFINITY,
            ..base
        },
        BlockPhysicsDef {
            per_cell_mass_override: Some(-0.5),
            ..base
        },
        BlockPhysicsDef {
            per_cell_mass_override: Some(f32::NAN),
            ..base
        },
    ];
    for def in cases {
        assert!(matches!(def.validate(), Err(PhysicsError::InvalidValue(_))));
        let mut b = PhysicsRegistryBuilder::with_defaults();
        assert!(matches!(
            b.register_block_physics("demo:bad", def, "demo"),
            Err(PhysicsError::InvalidValue(_))
        ));
    }
}

#[test]
fn block_physics_override_requires_explicit_manifest_deps() {
    let plate = BlockPhysicsDef::for_family(MaterialFamily::Metal).with_volume_fraction(0.20);
    let heavy = BlockPhysicsDef::for_family(MaterialFamily::Metal).with_volume_fraction(0.50);

    let mut conflict = PhysicsRegistryBuilder::with_defaults();
    conflict
        .register_block_physics("demo:hull", plate, "pack_a")
        .unwrap();
    conflict
        .register_block_physics("demo:hull", heavy, "pack_b")
        .unwrap();
    assert!(matches!(
        conflict.freeze(),
        Err(PhysicsError::ConflictingPairOverride { a, first, second, .. })
            if a == "demo:hull" && first == "pack_a" && second == "pack_b"
    ));

    let mut ordered = PhysicsRegistryBuilder::with_defaults();
    ordered.with_pack_deps("pack_b", ["pack_a".to_owned()]);
    ordered
        .register_block_physics("demo:hull", plate, "pack_a")
        .unwrap();
    ordered
        .register_block_physics("demo:hull", heavy, "pack_b")
        .unwrap();
    let frozen = ordered.freeze().unwrap();
    let got = frozen.block_physics("demo:hull").unwrap();
    assert!((got.volume_fraction - 0.50).abs() < 1e-6);
    assert!((got.effective_mass() - 3.90).abs() < 1e-5);
}
