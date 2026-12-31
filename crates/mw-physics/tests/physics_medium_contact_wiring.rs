//! `mw-physics` 介质、接触、重力、装甲、冻结注册表与固定步长接线集成测试。
use mw_motion::{Pose, Quat};
use mw_physics::contact::{normal_load_from_accel, solve_contact, ContactInput};
use mw_physics::{
    free_fall_accel, gas_buoyancy_delta, integrate_step_local, ArmorMaterialDef, AtmosphereProfile,
    BlockPhysicsDef, ContactState, DimensionId, FrameSample, GravityField, GravityTable,
    MaterialDef, MaterialFamily, MaterialId, MaterialPairOverride, MediumField, MediumTable,
    PhysicsError, PhysicsRegistry, PhysicsRegistryBuilder, StepClock, UniformGravity,
    DEFAULT_BASE_GRAVITY, DEFAULT_BASE_Y, DEFAULT_CUTOFF_ALT, DEFAULT_MATERIAL_ID,
    DEFAULT_TAPER_START, DROP_MATERIAL_ID, FIXED_DT, MAX_PLASTIC_DENT_RATIO, TICK_MS_50,
};

type Coord = i64;
const DT32: f32 = FIXED_DT as f32;
const UP: [f32; 3] = [0.0, 1.0, 0.0];

fn mat(id: &str) -> MaterialId {
    MaterialId::new(id).expect("valid id")
}

fn def(mu_s: f32, mu_k: f32, restitution: f32) -> MaterialDef {
    MaterialDef {
        static_friction: mu_s,
        kinetic_friction: mu_k,
        restitution,
    }
}

fn vec3_bits_eq(a: [f64; 3], b: [f64; 3]) {
    for i in 0..3 {
        assert_eq!(a[i].to_bits(), b[i].to_bits(), "axis {i}");
    }
}

fn contact(
    a: &MaterialId,
    b: &MaterialId,
    effective: MaterialDef,
    load: f32,
    rel_v: [f32; 3],
    ext_j: [f32; 3],
) -> ContactInput {
    ContactInput {
        contacting: true,
        mass: 1.0,
        dt: DT32,
        normal_local: UP,
        normal_load: load,
        rel_vel_local: rel_v,
        external_tangent_impulse: ext_j,
        material_a: a.clone(),
        material_b: b.clone(),
        effective,
    }
}

#[test]
fn medium_buoyancy_and_gravity_couple_across_altitude_and_dimension() {
    let mut media = MediumTable::default();
    let orbit = DimensionId::new("pack:orbit").unwrap();
    media.set_dimension(orbit, AtmosphereProfile::vacuum(0.0));
    let mut gravity = GravityTable::default();
    let hg_field = UniformGravity::new(DEFAULT_BASE_GRAVITY, 1.5, [0.0, -1.0, 0.0]).unwrap();
    gravity.set_dimension("pack:high_g", hg_field);
    gravity.set_dimension("pack:orbit", UniformGravity::zero());

    let (gas_k, rho_hull) = (420.0, 0.02);
    let mid_taper = (DEFAULT_TAPER_START + DEFAULT_CUTOFF_ALT) * 0.5;
    let alts = [
        DEFAULT_BASE_Y,
        DEFAULT_BASE_Y + 400.0,
        mid_taper,
        DEFAULT_CUTOFF_ALT,
    ];
    let (mut prev, mut net) = (f64::INFINITY, Vec::new());
    for y in alts {
        let m = media.sample("base:overworld", [0.0, y, 0.0], 0);
        let g = gravity.sample("base:overworld", [0.0, y, 0.0], 0);
        let d = gas_buoyancy_delta(m.air_density, m.temperature_k, gas_k);
        assert!(d <= prev);
        prev = d;
        let g_mag = free_fall_accel(&g, 2.5).unwrap()[1].abs();
        net.push(g_mag - (d / rho_hull) * g_mag);
    }
    assert_eq!(prev, 0.0);
    assert!(net[0] < net[3] && net[3] == DEFAULT_BASE_GRAVITY);

    let om = media.sample("pack:orbit", [0.0, DEFAULT_BASE_Y, 0.0], 100);
    assert_eq!(
        gas_buoyancy_delta(om.air_density, om.temperature_k, gas_k),
        0.0
    );
    assert_eq!(gravity.sample("pack:orbit", [0.0; 3], 100).accel, [0.0; 3]);

    let hg = gravity.sample("pack:high_g", [0.0; 3], 100);
    let a_light = free_fall_accel(&hg, 0.25).unwrap();
    let a_heavy = free_fall_accel(&hg, 80.0).unwrap();
    assert_eq!(a_light, a_heavy);
    assert!((hg.accel[1] + 30.0).abs() < 1e-12);
}

#[test]
fn gravity_and_medium_drive_contact_load_and_drop_slide() {
    let reg = PhysicsRegistry::with_defaults();
    let (drop, ice, plain) = (
        mat(DROP_MATERIAL_ID),
        mat("base:ice"),
        mat(DEFAULT_MATERIAL_ID),
    );
    let drop_ice = reg.resolve_pair_strict(&drop, &ice).unwrap();
    let drop_plain = reg.resolve_pair_strict(&drop, &plain).unwrap();
    assert!(reg.pair_override(&drop, &ice).is_some());
    assert!(drop_ice.kinetic_friction < drop_plain.kinetic_friction);

    let g = UniformGravity::overworld().sample("base:overworld", [0.0; 3], 0);
    let pose = Pose {
        at: [0.0; 3],
        turn: Quat::about([0.0, 0.0, 1.0], 0.15),
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let a_tilted = g.accel_in_frame(&pose).map(|v| v as f32);
    let load_vac = normal_load_from_accel(1.0, a_tilted, UP).unwrap();
    let eff = def(0.5, 0.3, 0.0);
    let ext = [-7.0 * DT32, 0.0, 0.0];
    let r_stat = solve_contact(&contact(&drop, &plain, eff, load_vac, [0.0; 3], ext)).unwrap();
    assert_eq!(r_stat.state, ContactState::Static);

    // 浮力抬升降低法向载荷后，相同切向冲量转为打滑；净向上时离地无摩擦。
    let load_buoy = normal_load_from_accel(1.0, [0.0, -8.0, 0.0], UP).unwrap();
    let r_slip = solve_contact(&contact(&drop, &plain, eff, load_buoy, [0.0; 3], ext)).unwrap();
    assert_eq!(r_slip.state, ContactState::Sliding);
    let load_lift = normal_load_from_accel(1.0, [0.0, 4.0, 0.0], UP).unwrap();
    let r_lift = solve_contact(&contact(
        &drop,
        &plain,
        eff,
        load_lift,
        [2.0, 0.0, 0.0],
        ext,
    ))
    .unwrap();
    assert_eq!(
        (load_lift, r_lift.state, r_lift.friction_impulse),
        (0.0, ContactState::None, [0.0; 3])
    );

    let slide = |pair: MaterialDef, other: &MaterialId| {
        let (mut vx, mut dist) = (4.0_f32, 0.0_f32);
        for _ in 0..120 {
            let r = solve_contact(&contact(
                &drop,
                other,
                pair,
                load_vac,
                [vx, 0.0, 0.0],
                [0.0; 3],
            ))
            .unwrap();
            let next = vx + r.friction_impulse[0];
            assert!(next >= 0.0 && next <= vx + 1e-6);
            vx = next;
            dist += vx * DT32;
        }
        dist
    };
    assert!(slide(drop_ice, &ice) > slide(drop_plain, &plain));
}

#[test]
fn frozen_registry_queries_armor_block_props_and_rejects_invalid() {
    let mut b = PhysicsRegistryBuilder::with_defaults();
    let (plate, rail) = (mat("ext_a:plate"), mat("ext_a:rail"));
    b.with_pack_deps("ext_b", ["ext_a".to_owned()]);
    b.register_material(plate.clone(), def(0.5, 0.4, 0.1), "ext_a")
        .unwrap();
    b.register_material(rail.clone(), def(0.4, 0.3, 0.05), "ext_a")
        .unwrap();
    b.register_block_material("ext_a:deck", plate.clone(), "ext_a")
        .unwrap();
    let deck = BlockPhysicsDef::for_family(MaterialFamily::Metal).with_volume_fraction(0.25);
    b.register_block_physics("ext_a:deck", deck, "ext_a")
        .unwrap();
    let armor_a = ArmorMaterialDef::baseline_steel();
    let armor_b = ArmorMaterialDef {
        yield_threshold: 1.35,
        seam_efficiency: 0.9,
        ..armor_a
    };
    b.register_armor_material(plate.clone(), armor_a, "ext_a")
        .unwrap();
    b.register_armor_material(plate.clone(), armor_b, "ext_b")
        .unwrap();
    let ov = |a: &MaterialId, c: &MaterialId, eff: MaterialDef, pack: &str| MaterialPairOverride {
        pair: (a.clone(), c.clone()),
        effective: eff,
        source_pack: pack.to_owned(),
    };
    b.register_pair_override(ov(&plate, &rail, def(0.35, 0.25, 0.0), "ext_a"))
        .unwrap();
    b.register_pair_override(ov(&rail, &plate, def(0.22, 0.14, 0.02), "ext_b"))
        .unwrap();

    let frozen = b.freeze().unwrap();
    assert_eq!(frozen.block_material("ext_a:deck"), Some(&plate));
    assert!((frozen.block_physics("ext_a:deck").unwrap().effective_mass() - 1.95).abs() < 1e-5);
    assert_eq!(frozen.armor_material(&plate), Some(armor_b));
    assert_eq!(frozen.override_log().len(), 1);
    let pair = frozen.resolve_pair_strict(&plate, &rail).unwrap();
    assert!((pair.kinetic_friction - 0.14).abs() < 1e-6);

    let ghost = mat("missing:ghost");
    let err = frozen.resolve_pair_strict(&plate, &ghost);
    assert!(matches!(err, Err(PhysicsError::UnknownReference(_))));
    let fb = frozen.resolve_pair(&plate, &ghost).unwrap();
    let base = frozen
        .resolve_pair(&plate, &mat(DEFAULT_MATERIAL_ID))
        .unwrap();
    assert_eq!(fb, base);

    let mut bad = PhysicsRegistryBuilder::with_defaults();
    let bad_armor = ArmorMaterialDef {
        max_plastic_dent: MAX_PLASTIC_DENT_RATIO + 0.1,
        ..armor_a
    };
    let r = bad.register_armor_material(mat("ext:bad"), bad_armor, "ext");
    assert!(matches!(r, Err(PhysicsError::InvalidValue(_))));
}

#[test]
fn coarse_and_fine_step_clock_produce_identical_coupled_state() {
    let (gravity, medium) = (UniformGravity::overworld(), AtmosphereProfile::overworld());
    let run = |poll_ms: u64| {
        let mut clock = StepClock::new(0);
        let (mut pos, mut vel) = ([0.0, DEFAULT_BASE_Y + 120.0, 0.0], [3.0, 0.0, -1.0]);
        let mut t = 0_u64;
        while t < 1200 {
            t = (t + poll_ms).min(1200);
            for _ in 0..clock.step_to_ms(t) {
                let g = gravity.sample("base:overworld", pos, clock.time_ms());
                let m = medium.sample("base:overworld", pos, clock.time_ms());
                let drag = -m.air_density * vel[0];
                let a = [g.accel[0] + drag, g.accel[1], g.accel[2]];
                let s = FrameSample::stationary(clock.time_ms(), a);
                integrate_step_local(&s, &mut pos, &mut vel, FIXED_DT);
            }
        }
        (clock.step_index(), clock.time_ms(), pos, vel)
    };
    let (fine, coarse) = (run(10), run(250));
    assert_eq!((fine.0, fine.1), (coarse.0, coarse.1));
    vec3_bits_eq(fine.2, coarse.2);
    vec3_bits_eq(fine.3, coarse.3);
}

#[test]
fn far_coord_64bit_boundaries_keep_medium_gravity_and_contact_finite() {
    let (media, gravity) = (MediumTable::default(), GravityTable::default());
    let om = media.sample("base:overworld", [0.0, DEFAULT_BASE_Y, 0.0], 0);
    let og = gravity.sample("base:overworld", [0.0, DEFAULT_BASE_Y, 0.0], 0);
    let far: Coord = 1_000_000_000_000;
    let coords: [(Coord, Coord, Coord); 3] = [
        (far, DEFAULT_BASE_Y as Coord, -far),
        (i64::MAX / 2, DEFAULT_BASE_Y as Coord, i64::MIN / 2),
        (-far, DEFAULT_CUTOFF_ALT as Coord + 400, far),
    ];
    for (cx, cy, cz) in coords {
        let pos = [cx as f64, cy as f64, cz as f64];
        let m = media.sample("base:overworld", pos, TICK_MS_50);
        let g = gravity.sample("base:overworld", pos, TICK_MS_50);
        assert!(m.air_density.is_finite() && m.ambient_pressure.is_finite());
        vec3_bits_eq(g.accel, og.accel);
        if cy == DEFAULT_BASE_Y as Coord {
            assert_eq!(m.air_density.to_bits(), om.air_density.to_bits());
            assert_eq!(m.ambient_pressure.to_bits(), om.ambient_pressure.to_bits());
        } else {
            assert_eq!((m.air_density, m.ambient_pressure), (0.0, 0.0));
        }
        let load = normal_load_from_accel(1.0, g.accel.map(|v| v as f32), UP).unwrap();
        assert!(load.is_finite() && load > 0.0);
    }
    let mut clock = StepClock::new(u64::MAX / 4);
    assert_eq!(clock.step_to_ms(u64::MAX / 4 + TICK_MS_50), 6);
    assert_eq!(clock.time_ms(), u64::MAX / 4 + TICK_MS_50);
}
