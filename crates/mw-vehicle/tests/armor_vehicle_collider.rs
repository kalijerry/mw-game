//! 载具各向异性装甲集成测试（S09 / #3584）：超阈值凹陷碰撞净空、座圈卡滞、维修与结构拆分。
mod common;
use common::{at, fill, run, Land};
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::{ArmorBudgetConfig, ArmorEvent, ArmorTuning, CellInput, StripAxis};
use mw_motion::Pose;
use mw_physics::{ArmorMaterialDef, MaterialId, UniformGravity, UniformMedium};
use mw_vehicle::{Cell, CraftId, Event, Grid, Tune, World};

const DT_120: f32 = 1.0 / 120.0;

fn world_120() -> World {
    let mut w = World::new(DT_120, Tune::default());
    w.set_medium_field(UniformMedium::overworld());
    w
}

fn weak_seam_cell(cell: [i32; 3], axis: StripAxis, normal: [i8; 3]) -> CellInput {
    let mut def = ArmorMaterialDef::baseline_steel();
    def.across_toughness_scale = 0.2;
    def.along_toughness_scale = 0.2;
    CellInput {
        cell,
        material: MaterialId::new("fragile_plate").expect("合法材料标识"),
        axis,
        plate_normal: normal,
        thickness: 0.5,
        armor_def: def,
    }
}

fn ap(origin: [f32; 3], dir: [f32; 3], impulse_mag: f32, penetration: f32) -> ShellImpact {
    ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: origin,
        ray_dir: dir,
        impulse_mag,
        penetration,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    }
}

fn total_linear_momentum(w: &World, ids: &[CraftId]) -> [f64; 3] {
    let mut sum = [0.0_f64; 3];
    for &id in ids {
        let Some(p) = w.pose(id) else { continue };
        let Some(s) = w.status(id) else { continue };
        let m = f64::from(s.mass);
        let com_off = p.way_out(s.center.map(f64::from));
        let v_com = [
            p.velocity[0] + p.spin[1] * com_off[2] - p.spin[2] * com_off[1],
            p.velocity[1] + p.spin[2] * com_off[0] - p.spin[0] * com_off[2],
            p.velocity[2] + p.spin[0] * com_off[1] - p.spin[1] * com_off[0],
        ];
        for i in 0..3 {
            sum[i] += m * v_com[i];
        }
    }
    sum
}

#[test]
fn dent_threshold_collider_clearance_ring_jam_and_repair_refresh() {
    let (land, mut w) = (Land::flat(), world_120());
    let mut g = Grid::new();
    fill(&mut g, [0, 0, 0], [4, 0, 2], Cell::block(2.0, 120.0));
    let id = w.add(g, &at(0.0, 0.0, 0.0)).unwrap();
    let mut tough_def = ArmorMaterialDef::baseline_steel();
    tough_def.across_toughness_scale = 10.0;
    tough_def.along_toughness_scale = 10.0;
    let plate: Vec<CellInput> = (0..=4)
        .flat_map(|x| {
            (0..=2).map(move |z| CellInput {
                cell: [x, 0, z],
                material: MaterialId::new("hull_steel").expect("合法材料标识"),
                axis: StripAxis::X,
                plate_normal: [0, 1, 0],
                thickness: 1.0,
                armor_def: tough_def,
            })
        })
        .collect();
    let tuning = ArmorTuning::default();
    w.attach_armor(id, &plate, [0, 0, 0], ArmorBudgetConfig::default(), tuning)
        .unwrap();

    // 1. 轻度打击：低于 dent_collision_threshold_ratio (0.15) 不触发碰撞体重建。
    let light = ap([2.5, 3.0, 1.5], [0.0, -1.0, 0.0], 2.2, 0.2);
    let rep_light = w.apply_shell_impacts(id, &[light]);
    assert!(!rep_light.collider_rebuilt);
    assert_eq!(w.armor_collider_rebuilds(id), 0);
    let drag_clean = w.turret_ring_drag(id, [1, 0, 1], 1).unwrap();
    assert!(!drag_clean.jammed && drag_clean.damping_multiplier >= 1.0);

    // 2. 重击直至超过阈值 (0.15) 并进一步触发座圈卡滞 (>= 0.27)。
    let heavy = ap([2.5, 3.0, 1.5], [0.0, -1.0, 0.0], 14.0, 0.2);
    for _ in 0..8 {
        w.apply_shell_impacts(id, &[heavy]);
    }
    let off = w.armor_clearance_offset(id, [2, 0, 1]).unwrap();
    assert!(
        off.abs() >= tuning.dent_collision_threshold_ratio,
        "off={off}"
    );
    assert!(w.armor_collider_rebuilds(id) >= 1, "越阈后必须重建碰撞体");
    let drag_jam = w.turret_ring_drag(id, [1, 0, 1], 1).unwrap();
    assert!(drag_jam.damping_multiplier > 2.0 && drag_jam.extra_drag > 0.0);
    assert!(drag_jam.jammed, "严重邻格凹陷须卡滞座圈: {drag_jam:?}");

    // 3. 在凹陷表面上方丢落重物，验证无 Rapier 接触爆炸。
    let mut crate_g = Grid::new();
    crate_g.set([0, 0, 0], Cell::block(1.0, 120.0));
    let box_id = w.add(crate_g, &at(2.0, 2.0, 1.0)).unwrap();
    let rebuilds_before = w.armor_collider_rebuilds(id);
    run(&mut w, &land, 90);
    let bp = w.pose(box_id).unwrap();
    let spd: f64 = bp.velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(
        bp.at.iter().all(|v| v.is_finite()) && spd < 20.0,
        "接触异常: {bp:?}"
    );
    assert_eq!(
        w.armor_collider_rebuilds(id),
        rebuilds_before,
        "静态接触不应重复重建"
    );

    // 4. 敲击整形目标格 [2, 0, 1] 至清零，确认面内邻格 [1, 0, 1] 偏移法线同步刷新；再修复全部凹陷确认归零与解除卡滞。
    let nb_before = w.armor_state(id).unwrap().normal_offset([1, 0, 1]);
    for _ in 0..10 {
        if w.repair_armor_dent(id, [2, 0, 1]).is_none() {
            break;
        }
    }
    assert_eq!(w.armor_clearance_offset(id, [2, 0, 1]).unwrap(), 0.0);
    let nb_after = w.armor_state(id).unwrap().normal_offset([1, 0, 1]);
    assert_ne!(
        nb_before, nb_after,
        "修平 [2,0,1] 后邻格 [1,0,1] 偏移法线须同步刷新"
    );
    let dented: Vec<[i32; 3]> = w.armor_state(id).unwrap().cells().keys().copied().collect();
    for cell in dented {
        for _ in 0..10 {
            if w.repair_armor_dent(id, cell).is_none() {
                break;
            }
        }
    }
    assert!(w
        .armor_state(id)
        .unwrap()
        .normal_offset([1, 0, 1])
        .is_none());
    assert!(w
        .turret_ring_drag(id, [1, 0, 1], 1)
        .is_some_and(|d| !d.jammed));
}

#[test]
fn critical_seam_sever_triggers_split_and_conserves_momentum() {
    let (land, mut w) = (Land::sky(), world_120());
    w.set_gravity_field(UniformGravity::zero());
    let mut g = Grid::new();
    fill(&mut g, [0, 0, 0], [3, 0, 1], Cell::block(2.0, 120.0));
    let id = w
        .add(
            g,
            &Pose {
                velocity: [0.0, 0.0, -5.0],
                ..at(0.0, 50.0, 0.0)
            },
        )
        .unwrap();
    let mut inputs = Vec::new();
    for x in 0..=3 {
        for z in 0..=1 {
            inputs.push(weak_seam_cell([x, 0, z], StripAxis::Z, [0, 1, 0]));
        }
    }
    w.attach_armor(
        id,
        &inputs,
        [0, 0, 0],
        ArmorBudgetConfig::default(),
        ArmorTuning::default(),
    )
    .unwrap();
    let orig_cells = w.grid(id).unwrap().len();
    let p_before = total_linear_momentum(&w, &[id]);

    let mut children: Vec<CraftId> = Vec::new();
    let mut fired_j = [0.0_f64; 3];
    for z in [0.5_f32, 1.5_f32] {
        let shot = ap([2.5, 3.0, z], [0.0, -1.0, 0.0], 25.0, 3.0);
        for _ in 0..4 {
            let mut ids_now = vec![id];
            ids_now.extend_from_slice(&children);
            let v0 = total_linear_momentum(&w, &ids_now);
            let rep = w.apply_shell_impacts(id, &[shot]);
            for ev in &rep.events {
                if let Event::Split { from, into } = *ev {
                    assert_eq!(from, id);
                    children.push(into);
                }
            }
            if rep
                .armor_events
                .iter()
                .any(|e| matches!(e, ArmorEvent::BallisticHit { .. }))
            {
                let mut ids_after = vec![id];
                ids_after.extend_from_slice(&children);
                let v1 = total_linear_momentum(&w, &ids_after);
                for i in 0..3 {
                    fired_j[i] += v1[i] - v0[i];
                }
            }
            if !children.is_empty() {
                break;
            }
        }
        if !children.is_empty() {
            break;
        }
    }
    assert!(!children.is_empty(), "关键接缝全断必须触发 Event::Split");
    assert!(children.iter().all(|&c| c != id));
    let total_cells: usize = w.grid(id).unwrap().len()
        + children
            .iter()
            .map(|&c| w.grid(c).unwrap().len())
            .sum::<usize>();
    assert_eq!(total_cells, orig_cells);
    let mut all_ids = vec![id];
    all_ids.extend_from_slice(&children);
    let p_after = total_linear_momentum(&w, &all_ids);
    for i in 0..3 {
        let expected = p_before[i] + fired_j[i];
        assert!(
            (p_after[i] - expected).abs() < 1e-2,
            "拆分须守恒动量 axis={i}: actual={}, expected={expected}",
            p_after[i]
        );
    }
    run(&mut w, &land, 10);
    assert!(all_ids.iter().all(|&cid| w.pose(cid).is_some()));
}
