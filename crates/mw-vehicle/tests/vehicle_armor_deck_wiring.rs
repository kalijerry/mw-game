//! `mw-vehicle` 装甲、甲板求解与撞击损坏接线集成测试（Refs #6272）。
mod common;
use common::{at, fill, slab, Land};
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::{ArmorBudgetConfig, ArmorError, ArmorTuning, CellInput, SeamId, StripAxis};
use mw_motion::{Pose, Quat};
use mw_physics::{ArmorMaterialDef, ContactState, MaterialDef, MaterialId, UniformGravity};
use mw_vehicle::{
    calibrated_armor_budget, Cell, CraftId, Event, Grid, Refuse, RingDeck, Tune, World, FARTHEST,
};

const DT_60: f32 = 1.0 / 60.0;
const DT_120: f32 = 1.0 / 120.0;

fn vacuum_world(dt: f32) -> World {
    let tune = Tune {
        gravity: 0.0,
        air: 0.0,
        water: 0.0,
        water_damp: 0.0,
        break_craft: false,
        break_ground: false,
        ..Tune::default()
    };
    let mut w = World::new(dt, tune);
    w.set_gravity_field(UniformGravity::zero());
    w
}

fn weak_plate(cell: [i64; 3], axis: StripAxis, plate_normal: [i8; 3]) -> CellInput {
    let mut armor_def = ArmorMaterialDef::baseline_steel();
    armor_def.across_toughness_scale = 0.2;
    armor_def.along_toughness_scale = 0.2;
    let material = MaterialId::new("test_plate").expect("合法材料标识");
    CellInput {
        cell: cell.map(|v| v as _),
        material,
        axis,
        plate_normal,
        thickness: 0.5,
        armor_def,
    }
}

fn ap_hit(ray_origin: [f32; 3], ray_dir: [f32; 3], impulse_mag: f32, pen: f32) -> ShellImpact {
    ShellImpact {
        kind: ShellKind::Ap,
        ray_origin,
        ray_dir,
        impulse_mag,
        penetration: pen,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    }
}

fn deck(omega_z: f64, r_in: f64, half_w: f64, thick: f64, mu: f32, rest: f32) -> RingDeck {
    let mat = MaterialDef {
        static_friction: mu,
        kinetic_friction: mu,
        restitution: rest,
    };
    let pose = Pose {
        spin: [0.0, 0.0, omega_z],
        turn: Quat::IDENTITY,
        ..Pose::REST
    };
    RingDeck::with_effective_material(pose, r_in, half_w, thick, MaterialId("test:d".into()), mat)
}

#[test]
fn armor_attach_rejections_and_unarmored_queries() {
    let mut w = vacuum_world(DT_120);
    let block = Cell::block(1.0, 60.0);
    let id = w.add(slab([2, 1, 1], block), &at(0.0, 0.0, 0.0)).unwrap();
    let plate = [weak_plate([0, 0, 0], StripAxis::X, [0, 1, 0])];
    let (budget, tuning) = (calibrated_armor_budget(), ArmorTuning::default());

    assert!(
        budget.max_propagation_hops > 0 && budget.lod_coarse_distance > budget.lod_full_distance
    );
    let bad_id = w.attach_armor(CraftId(999), &plate, [0, 0, 0], budget, tuning);
    assert!(matches!(bad_id, Err(ArmorError::InvalidInput(_))));
    let bad_tuning = ArmorTuning {
        dent_collision_threshold_ratio: f32::NAN,
        ..tuning
    };
    assert!(w
        .attach_armor(id, &plate, [0, 0, 0], budget, bad_tuning)
        .is_err());

    assert!(w.armor_state(id).is_none() && w.armor_topology(id).is_none());
    assert!(w.armor_clearance_offset(id, [0, 0, 0]).is_none());
    assert!(w.turret_ring_drag(id, [0, 0, 0], 1).is_none());
    assert!(w.repair_armor_dent(id, [0, 0, 0]).is_none());
    assert!(w.repair_armor_weld(id, SeamId(0)).is_none());
    assert_eq!(w.armor_collider_rebuilds(id), 0);

    let miss = ap_hit([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], 5.0, 1.0);
    let rep = w.apply_shell_impacts(CraftId(999), &[miss]);
    assert!(rep.events.is_empty() && rep.armor_events.is_empty());
    assert!(!rep.collider_rebuilt && !rep.skipped_dormant);
}

#[test]
fn armor_detach_prunes_topology_and_weld_restores_seam() {
    let (land, mut w) = (Land::sky(), vacuum_world(DT_120));
    let (budget, tuning) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let mut g = Grid::new();
    fill(&mut g, [0, 0, 0], [3, 0, 1], Cell::block(2.0, 120.0));
    let id = w.add(g, &at(0.0, 10.0, 0.0)).unwrap();
    let plates: Vec<_> = (0..=3)
        .flat_map(|x| (0..=1).map(move |z| weak_plate([x, 0, z], StripAxis::Z, [0, 1, 0])))
        .collect();
    w.attach_armor(id, &plates, [0, 0, 0], budget, tuning)
        .unwrap();
    let orig_cells = w.grid(id).unwrap().len();
    let orig_topo_cells = w.armor_topology(id).unwrap().cell_count();
    let mut split_into = Vec::new();
    for z in [0.5_f32, 1.5_f32] {
        let shot = ap_hit([2.5, 3.0, z], [0.0, -1.0, 0.0], 25.0, 3.0);
        for _ in 0..4 {
            for ev in w.apply_shell_impacts(id, &[shot]).events {
                if let Event::Split { from, into } = ev {
                    assert_eq!(from, id);
                    split_into.push(into);
                }
            }
            if !split_into.is_empty() {
                break;
            }
        }
        if !split_into.is_empty() {
            break;
        }
    }
    assert!(!split_into.is_empty(), "断缝脱落应产生拆分载具");
    let rest: usize = split_into.iter().map(|&c| w.grid(c).unwrap().len()).sum();
    assert_eq!(w.grid(id).unwrap().len() + rest, orig_cells);
    assert!(w.armor_topology(id).unwrap().cell_count() < orig_topo_cells);

    let hull = slab([4, 2, 3], Cell::block(2.0, 120.0));
    let wid = w.add(hull, &at(20.0, 10.0, 0.0)).unwrap();
    let wp: Vec<_> = (0..=3)
        .flat_map(|x| (0..=2).map(move |z| weak_plate([x, 0, z], StripAxis::Z, [0, 1, 0])))
        .collect();
    w.attach_armor(wid, &wp, [0, 0, 0], budget, tuning).unwrap();
    let hit = ap_hit([1.5, -2.0, 1.5], [0.0, 1.0, 0.0], 20.0, 3.0);
    let mut sev = Vec::new();
    for _ in 0..6 {
        w.apply_shell_impacts(wid, &[hit]);
        sev = w
            .armor_state(wid)
            .unwrap()
            .severed_seams()
            .iter()
            .copied()
            .collect();
        if !sev.is_empty() {
            break;
        }
    }
    assert!(!sev.is_empty(), "应产生可焊接断缝");
    assert!(w.repair_armor_weld(wid, sev[0]).is_some());
    assert!(w.armor_state(wid).unwrap().severed_seam_count() < sev.len());
    w.step(&land);
}

#[test]
fn deck_solver_skips_degenerate_or_outside_and_bounces_with_restitution() {
    let land = Land::sky();
    let mut w = vacuum_world(DT_60);
    let start = Pose {
        velocity: [0.0, 0.0, 2.0],
        ..at(49.5, 0.0, 20.0)
    };
    let unit = slab([1, 1, 1], Cell::block(1.0, 100.0));
    let id = w.add(unit.clone(), &start).unwrap();
    w.set_ring_decks(vec![
        deck(0.2, 0.0, 10.0, 5.0, 0.5, 0.0),
        deck(0.2, 50.0, 0.0, 5.0, 0.5, 0.0),
        deck(0.2, 50.0, 10.0, 0.0, 0.5, 0.0),
        deck(0.2, 50.0, 10.0, 5.0, 0.5, 0.0),
    ]);
    w.step(&land);
    assert!(w.last_deck_contacts().is_empty());
    assert!((w.pose(id).unwrap().velocity[2] - 2.0).abs() < 1e-5);

    let mut wb = vacuum_world(DT_60);
    let hit_pose = Pose {
        velocity: [4.0, 0.0, 0.0],
        ..at(49.2, -0.5, -0.5)
    };
    let bid = wb.add(unit, &hit_pose).unwrap();
    wb.set_ring_decks(vec![deck(0.0, 50.0, 10.0, 8.0, 0.2, 0.6)]);
    wb.step(&land);
    let cs = wb.last_deck_contacts();
    assert!(!cs.is_empty() && cs.iter().any(|c| c.normal_impulse > 0.0));
    let vb = wb.pose(bid).unwrap().velocity;
    assert!(vb[0] < 0.0 && vb.iter().all(|v| v.is_finite()), "{vb:?}");
}

#[test]
fn damage_loose_body_does_not_shatter_self_or_terrain() {
    let land = Land {
        toughness: 5.0,
        ..Land::new(|c| c[2] < -10)
    };
    let tune = Tune {
        gravity: 0.0,
        break_craft: true,
        break_ground: true,
        ..Tune::default()
    };
    let start = Pose {
        velocity: [0.0, 0.0, -30.0],
        ..at(0.0, 0.0, 0.0)
    };
    let cube = slab([3, 3, 3], Cell::block(2.0, 50.0));
    let mut w_loose = World::new(DT_60, tune);
    w_loose.add_loose(cube.clone(), &start).unwrap();
    let mut loose_broken = 0_usize;
    for _ in 0..80 {
        loose_broken += w_loose
            .step(&land)
            .into_iter()
            .filter(|e| matches!(e, Event::CellBroken { .. } | Event::GroundBroken(_)))
            .count();
    }
    assert_eq!(loose_broken, 0, "无核心下落体不得碎裂或撞碎地形");

    let mut w_solid = World::new(DT_60, tune);
    w_solid.add(cube, &start).unwrap();
    let mut ground_broken = 0_usize;
    for _ in 0..80 {
        ground_broken += w_solid
            .step(&land)
            .into_iter()
            .filter(|e| matches!(e, Event::GroundBroken(_)))
            .count();
    }
    assert!(ground_broken > 0, "普通载具同速撞击软墙应产生 GroundBroken");
}

#[test]
fn deck_determinism_step_stability_and_far_coord_boundary() {
    let unit = slab([1, 1, 1], Cell::block(1.0, 100.0));
    let run_deck = |dt: f32, steps: usize| -> (Pose, Vec<ContactState>) {
        let mut w = vacuum_world(dt);
        let p0 = Pose {
            velocity: [0.0, 8.0, 0.0],
            ..at(49.0, -0.5, -0.5)
        };
        let id = w.add(unit.clone(), &p0).unwrap();
        w.set_ring_decks(vec![deck(0.2, 50.0, 10.0, 8.0, 0.4, 0.0)]);
        for _ in 0..steps {
            w.step(&Land::sky());
        }
        let st = w.last_deck_contacts().iter().map(|c| c.state).collect();
        (w.pose(id).unwrap(), st)
    };
    let (p1, s1) = run_deck(DT_60, 60);
    let (p2, s2) = run_deck(DT_60, 60);
    assert_eq!((p1, s1), (p2, s2), "相同输入与步长须位级一致");

    let (pf, _) = run_deck(DT_120, 120);
    assert!(pf.at.iter().chain(&pf.velocity).all(|v| v.is_finite()));
    let vc = p1.velocity[0].hypot(p1.velocity[1]);
    let vf = pf.velocity[0].hypot(pf.velocity[1]);
    assert!(vc > 8.0 && vf > 8.0 && (vc - vf).abs() < 0.5, "{vc} {vf}");

    let far_sector: i64 = 10_000_000_000;
    let local_x = ((far_sector + 49) - far_sector) as f64;
    let mut w_far = vacuum_world(DT_60);
    assert_eq!(
        w_far.add(unit.clone(), &at(FARTHEST, 0.0, 0.0)),
        Err(Refuse::BadPose)
    );
    let id_ok = w_far
        .add(unit.clone(), &at(FARTHEST - 1.0, 0.0, 0.0))
        .unwrap();
    assert!(w_far.pose(id_ok).is_some());
    let p_local = Pose {
        velocity: [0.0, 8.0, 0.0],
        ..at(local_x, -0.5, -0.5)
    };
    let id_local = w_far.add(unit, &p_local).unwrap();
    w_far.set_ring_decks(vec![deck(0.2, 50.0, 10.0, 8.0, 0.4, 0.0)]);
    w_far.step(&Land::sky());
    assert!(w_far
        .last_deck_contacts()
        .iter()
        .any(|c| c.craft == id_local));
}
