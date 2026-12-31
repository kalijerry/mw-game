//! `mw-space-walk` 舱室、居住舱姿态约束、大环存档编解码及远坐标接线集成测试。
use glam::{DVec3, Vec3};
use mw_motion::{Pose, Quat, Seat, Time};
use mw_physics::{
    FrameSample, MaterialDef, MaterialId, PhysicsError, DEFAULT_BASE_GRAVITY, FIXED_DT,
};
use mw_player::{Carried, Look, PlayerConfig};
use mw_ring::{RingShape, Zone};
use mw_space::{Grid, Mover, Placed};
use mw_space_store::Spaces;
use mw_space_walk::*;
use mw_world::{from_i64, sim_range::SimRange, ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

fn stone() -> (MaterialId, MaterialDef) {
    let d = MaterialDef {
        static_friction: 0.9,
        kinetic_friction: 0.75,
        restitution: 0.0,
    };
    (MaterialId("base:stone".into()), d)
}

fn contact_in(zone: Zone, constraint: Option<SurfaceConstraint>) -> SurfaceContactInput {
    let (material_b, effective) = stone();
    SurfaceContactInput {
        mass: 1.0,
        feet_touching: true,
        gap: 0.0,
        zone,
        material_a: MaterialId("base:player".into()),
        material_b,
        effective,
        constraint,
        wish_vel_local: None,
    }
}

#[test]
fn cabin_seat_unseat_jump_far_coord_and_errors() {
    let (id, def) = stone();
    let deck = CabinDeck::level(id.clone(), def, Some(0.0));
    let mut occ = CabinOccupant::seated([1.0, 0.5, -2.0], id.clone(), def);
    let sample = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [12.0, 0.0, -6.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    assert!(
        step_cabin_occupant(&mut occ, &sample, &deck, &[], [0.0; 3], FIXED_DT)
            .unwrap()
            .is_none()
    );
    occ.jump([0.0, 1.0, 0.0], 5.0);
    assert_eq!((occ.pos_local, occ.vel_local), ([1.0, 0.5, -2.0], [0.0; 3]));
    occ.unseat([2.0, 0.0, 0.0]);
    assert!(occ.mode == OccupantMode::Deck && occ.on_deck);
    occ.jump([0.0, 1.0, 0.0], 3.0);
    assert!(!occ.on_deck && (occ.vel_local[1] - 3.0).abs() < 1e-12);
    let bad = CabinDeck {
        normal_local: [0.0; 3],
        ..deck.clone()
    };
    let e0 = step_cabin_occupant(&mut occ, &sample, &deck, &[], [0.0; 3], 0.0);
    let e1 = step_cabin_occupant(&mut occ, &sample, &bad, &[], [0.0; 3], 0.01);
    assert!(matches!(
        (e0, e1),
        (
            Err(PhysicsError::InvalidValue(_)),
            Err(PhysicsError::InvalidValue(_))
        )
    ));
    let far = 1_000_000_000_000_f64;
    let pose = Pose {
        at: [far, 64.0, -far],
        turn: Quat::IDENTITY,
        velocity: [10.0, 0.0, -5.0],
        spin: [0.0; 3],
    };
    let placed = Placed {
        grid: Grid::Straight,
        pose,
    };
    let outer = occ.to_outer(&placed);
    assert_eq!(
        outer,
        leave_cabin_mover(&placed, occ.pos_local, occ.vel_local)
    );
    let back = CabinOccupant::from_outer(&placed, outer, id, def);
    assert!((back.pos_local[0] - occ.pos_local[0]).abs() < 1e-3);
}

#[test]
fn habitat_pose_lerp_and_constraint_power_off() {
    let grid = Grid::Ring(RingShape::standard());
    let qa = Quat::about([0.0, 1.0, 0.0], 0.4);
    let pa = Pose {
        at: [0.0, 10.0, 20.0],
        turn: qa,
        velocity: [2.0, 0.0, 0.0],
        spin: [0.0, 0.0, 0.1],
    };
    let pb = Pose {
        at: [10.0, 30.0, 40.0],
        turn: Quat(qa.0.map(|v| -v)),
        velocity: [6.0, 4.0, 2.0],
        spin: [0.0, 0.0, 0.3],
    };
    let (a, b) = (Placed { grid, pose: pa }, Placed { grid, pose: pb });
    let mid = lerp_placed(&a, &b, 0.5).pose;
    assert_eq!((mid.at, mid.velocity), ([5.0, 20.0, 30.0], [4.0, 2.0, 1.0]));
    assert!((mid.spin[2] - 0.2).abs() < 1e-12);
    assert!((mid.turn.0.iter().map(|v| v * v).sum::<f64>().sqrt() - 1.0).abs() < 1e-12);
    assert_eq!(lerp_placed(&a, &b, 1.0 - 1e-10).pose, pb);

    let s = FrameSample::stationary(0, [0.0; 3]);
    let boots = SurfaceConstraint::mag_boots(15.0, 0.5);
    let step = |c, gap| {
        let (mut p, mut v) = ([0.0, -20.0, 5.0], [0.0; 3]);
        let inp = SurfaceContactInput {
            gap,
            ..contact_in(Zone::Outer, Some(c))
        };
        step_rotating_point(&s, &mut p, &mut v, [0.0, -1.0, 0.0], 0.0, &inp, FIXED_DT)
            .0
            .force_source
    };
    assert_eq!(step(boots, 0.0), Some(ForceSource::ExplicitConstraint));
    assert_eq!(
        step(
            SurfaceConstraint {
                powered: false,
                ..boots
            },
            0.0
        ),
        Some(ForceSource::Unsupported)
    );
    assert_eq!(step(boots, 1.0), Some(ForceSource::Unsupported));
}

#[test]
fn habitat_rider_state_and_far_coord_sim_range() {
    let mut r = Rider::default();
    r.set_substep_accum(0.004);
    assert!((r.substep_accum() - 0.004).abs() < 1e-6);
    for bad in [-1.0, f32::NAN, f32::INFINITY] {
        r.set_substep_accum(bad);
        assert_eq!(r.substep_accum(), 0.0);
    }
    let tether = SurfaceConstraint::tether(6.0, Some(10.0), 1.5);
    r.set_constraint(Some(tether));
    r.set_external_gravity([0.0, -9.8, 0.0]);
    assert_eq!(r.constraint(), Some(tether));
    assert_eq!(r.external_gravity(), [0.0, -9.8, 0.0]);
    assert!(!r.contact().is_supported());
    let mut spaces = Spaces::new();
    let k = spaces.create(None);
    assert_eq!(ring_shape_of(spaces.get(k).unwrap()), RingShape::standard());
    let shape = RingShape::standard();
    let far_c = 1_000_000_000_i64;
    let p = Pose {
        at: [(far_c * i64::from(CHUNK_SIZE)) as f64, 128.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let (y, z) = (from_i64(4).unwrap(), from_i64(0).unwrap());
    let hit = SimRange::new(
        vec![ChunkPos::new(from_i64(far_c).unwrap(), y, z)],
        16,
        BTreeSet::new(),
    );
    let miss = SimRange::new(vec![ChunkPos::new(z, y, z)], 2, BTreeSet::new());
    assert!(ring_intersects_sim_range(p, shape, &hit));
    assert!(!ring_intersects_sim_range(p, shape, &miss));
    assert!(placed_intersects_sim_range(
        Placed {
            grid: Grid::Ring(shape),
            pose: p,
        },
        None,
        &hit
    ));
}

#[test]
fn ring_save_decode_roundtrip_and_errors() {
    let ring = Ring {
        seat: Seat {
            at: [12.5, 256.0, -33.75],
            turn: Quat::about([0.0, 1.0, 0.0], 0.25),
        },
        drive: Ring::drive_between_periods(0, 24.0, 12.0, 5000),
    };
    let mut player = SavedRingPlayer::from_carried(Carried {
        pos: DVec3::new(4.2, 0.5, 11.3),
        previous: DVec3::new(4.0, 0.5, 11.2),
        vel: Vec3::new(1.5, -0.25, 0.5),
        look: Look {
            yaw: 0.9,
            pitch: -0.2,
        },
    });
    player.on_ground = true;
    player.crouching = true;
    player.material = Some("base:steel".into());
    player.constraint = Some(SurfaceConstraint::tether(7.5, None, 2.0));
    player.substep_accum = 0.002;
    let state = RingSaveState {
        version: RING_NOTE_VERSION,
        ring,
        time_ms: Some(9876),
        dim: Some("base:orbit".into()),
        player: Some(player),
        extensions: vec![RING_VACUUM_TAG.into(), "custom_note 42".into()],
        migrated_from_legacy: false,
        unrecovered_fields: Vec::new(),
    };
    let bytes = encode_ring_state(&state);
    let back = decode_ring_state(&bytes).unwrap();
    assert_eq!((back.ring, back.time_ms), (ring, Some(9876)));
    assert_eq!(back.extensions, state.extensions);
    back.check_dim("base:orbit").unwrap();
    assert!(matches!(
        back.check_dim("other"),
        Err(RingDecodeError::DimensionMismatch { .. })
    ));
    let p = back.player.unwrap();
    assert!(p.on_ground && p.crouching && p.material.as_deref() == Some("base:steel"));
    assert_eq!(p.constraint.unwrap().kind, ConstraintKind::Tether);
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(
        decode_ring_state(&[0xff]).unwrap_err(),
        RingDecodeError::InvalidUtf8
    );
    for (from, to, expected) in [
        ("version 2", "version 7", RingDecodeError::UnknownVersion(7)),
        ("seat ", "xseat ", RingDecodeError::MissingField("seat")),
        ("drive ", "xdrive ", RingDecodeError::MissingField("drive")),
        (
            "substep 0.002",
            "substep -0.1",
            RingDecodeError::InvalidNumber("substep"),
        ),
        (
            "tether 1 7.5 none 2",
            "bad 1 7.5 none 2",
            RingDecodeError::InvalidConstraint,
        ),
    ] {
        let got = decode_ring_state(text.replace(from, to).as_bytes()).unwrap_err();
        assert_eq!(got, expected);
    }
}

#[test]
fn ring_step_coarse_vs_fine_determinism() {
    let shape = RingShape::standard();
    let cfg = PlayerConfig::default();
    assert!(resolve_player_surface(&cfg, &MaterialId("base:stone".into())).static_friction > 0.0);
    assert_eq!(zone_at(&Grid::Straight, [0.0, 0.0, 100.0]), Zone::Inner);
    assert_eq!(zone_at(&Grid::Ring(shape), [0.0, 0.0, 10.5]), Zone::Inner);
    let ring = Ring {
        seat: Seat {
            at: [1_000_000.0, 500.0, -1_000_000.0],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, DEFAULT_BASE_GRAVITY, false),
    };
    let init = Mover {
        at: [5.0, 0.0, 10.5],
        velocity: [1.5, 0.0, 0.0],
    };
    let input = contact_in(Zone::Inner, None);
    let run = |dt: f64, steps: usize| {
        let (mut m, mut load) = (init, 0.0);
        for k in 0..steps {
            let t_ms = (k as f64 * dt * 1000.0).round() as i64;
            let (placed, s) = ring
                .frame_sample_for(shape, Time::from_ms(t_ms), [0.0; 3])
                .unwrap();
            load = step_ring_point(&placed, &s, &mut m, &input, dt)
                .0
                .normal_load_per_mass;
        }
        (m, load)
    };
    let (ca, la) = run(FIXED_DT, 60);
    let (cb, lb) = run(FIXED_DT, 60);
    let (fine, lf) = run(FIXED_DT * 0.5, 120);
    assert_eq!((ca, la), (cb, lb));
    assert!((ca.at[0] - fine.at[0]).abs() < 0.05 && (la - lf).abs() < 0.5);
}
