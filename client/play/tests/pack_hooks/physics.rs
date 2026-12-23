//! 双地砖材质声明与注册表一致性测试，不开世界。
use mw_packs::PackPhysics;
use mw_physics::contact::{normal_load_from_accel, solve_contact, ContactInput};
use mw_physics::{MaterialDef, MaterialId, MaterialPairOverride, FIXED_DT};
use mw_play::{build_physics_with, physics_registry, GameplayPack};
use mw_runtime::{resolve_packs, ENGINE_VERSION};

struct TwoTilePack {
    mu_a: f32,
    mu_b: f32,
}

impl GameplayPack for TwoTilePack {
    fn id(&self) -> &'static str {
        "test:two_tiles"
    }

    fn physics(&self) -> PackPhysics {
        let probe = MaterialId("test:probe".into());
        let a = MaterialId("test:tile_a".into());
        let b = MaterialId("test:tile_b".into());
        PackPhysics {
            materials: vec![
                (
                    probe.clone(),
                    MaterialDef {
                        static_friction: 1.0,
                        kinetic_friction: 1.0,
                        restitution: 0.0,
                    },
                ),
                (
                    a.clone(),
                    MaterialDef {
                        static_friction: self.mu_a + 0.1,
                        kinetic_friction: self.mu_a,
                        restitution: 0.0,
                    },
                ),
                (
                    b.clone(),
                    MaterialDef {
                        static_friction: self.mu_b + 0.1,
                        kinetic_friction: self.mu_b,
                        restitution: 0.0,
                    },
                ),
            ],
            block_materials: vec![
                ("test:floor_a".into(), a.clone()),
                ("test:floor_b".into(), b.clone()),
            ],
            block_physics: Vec::new(),
            pair_overrides: vec![
                MaterialPairOverride {
                    pair: (probe.clone(), a),
                    effective: MaterialDef {
                        static_friction: self.mu_a + 0.1,
                        kinetic_friction: self.mu_a,
                        restitution: 0.0,
                    },
                    source_pack: String::new(),
                },
                MaterialPairOverride {
                    pair: (probe, b),
                    effective: MaterialDef {
                        static_friction: self.mu_b + 0.1,
                        kinetic_friction: self.mu_b,
                        restitution: 0.0,
                    },
                    source_pack: String::new(),
                },
            ],
        }
    }
}

fn slide_on(pack_phys: &mw_physics::PhysicsRegistry, block: &str) -> f64 {
    let probe = MaterialId("test:probe".into());
    let mat = pack_phys.block_material_or_default(block);
    let effective = pack_phys.resolve_pair_strict(&probe, &mat).unwrap();
    let n_load = normal_load_from_accel(1.0, [0.0, -10.0, 0.0], [0.0, 1.0, 0.0]).unwrap();
    let (mut vx, mut x) = (4.0_f64, 0.0_f64);
    for _ in 0..360 {
        if vx <= 0.0 {
            break;
        }
        let res = solve_contact(&ContactInput {
            contacting: true,
            mass: 1.0,
            dt: FIXED_DT as f32,
            normal_local: [0.0, 1.0, 0.0],
            normal_load: n_load,
            rel_vel_local: [vx as f32, 0.0, 0.0],
            external_tangent_impulse: [0.0; 3],
            material_a: probe.clone(),
            material_b: mat.clone(),
            effective,
        })
        .unwrap();
        vx += f64::from(res.friction_impulse[0]);
        x += vx * FIXED_DT;
    }
    x
}

#[test]
fn play_host_builds_same_physics_registry_and_swaps_tile_slides_by_data() {
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    let expected = mw_packs::builtin().build_physics_registry(&empty).unwrap();
    let actual = physics_registry(&empty).unwrap();
    assert_eq!(actual, expected);

    let p1 = build_physics_with(
        &empty,
        &[Box::new(TwoTilePack {
            mu_a: 0.4,
            mu_b: 0.2,
        })],
    )
    .unwrap();
    let p2 = build_physics_with(
        &empty,
        &[Box::new(TwoTilePack {
            mu_a: 0.2,
            mu_b: 0.4,
        })],
    )
    .unwrap();
    assert!((slide_on(&p1, "test:floor_a") - 2.0).abs() <= 0.05);
    assert!((slide_on(&p1, "test:floor_b") - 4.0).abs() <= 0.05);
    assert!((slide_on(&p2, "test:floor_a") - 4.0).abs() <= 0.05);
    assert!((slide_on(&p2, "test:floor_b") - 2.0).abs() <= 0.05);
}
