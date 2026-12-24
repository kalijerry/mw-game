//! 从 `seam_fracture` 拆出：`detached_fragment_detection_handles_loops_anchors_and_budget`、`field_repairs_weld_hammer_and_patch_arrest`。

use super::*;

#[test]
fn detached_fragment_detection_handles_loops_anchors_and_budget() {
    let budget = ArmorBudgetConfig::default();
    let topo = compile_topology(&panel(4), &budget).unwrap();
    let mut state = ArmorState::new();
    for id in 0..3 {
        state.mark_seam_severed(SeamId(id));
    }
    assert!(find_detached_fragments([0, 0, 0], &topo, &state, &budget).is_empty());
    state.mark_seam_severed(SeamId(3));
    assert_eq!(
        find_detached_fragments([0, 0, 0], &topo, &state, &budget),
        vec![vec![[0, 0, 1], [1, 0, 1], [2, 0, 1], [3, 0, 1]]]
    );

    let mut cross_cells = panel(4);
    cross_cells.push(cell_of([1, 1, 0], StripAxis::Z, [0, 1, 0]));
    cross_cells.push(cell_of([1, 1, 1], StripAxis::Z, [0, 1, 0]));
    let cross_topo = compile_topology(&cross_cells, &budget).unwrap();
    assert!(find_detached_fragments([0, 0, 0], &cross_topo, &state, &budget).is_empty());

    // 多碎片按首格坐标升序排序并受 max_fragment_bodies 截断
    let mut triple_cells = panel(2);
    triple_cells.push(cell_of([0, 0, 2], StripAxis::X, [0, 1, 0]));
    triple_cells.push(cell_of([1, 0, 2], StripAxis::X, [0, 1, 0]));
    let triple = compile_topology(&triple_cells, &budget).unwrap();
    let mut t_state = ArmorState::new();
    for seam in triple.seams() {
        t_state.mark_seam_severed(seam.id);
    }
    let all = find_detached_fragments([0, 0, 0], &triple, &t_state, &budget);
    assert_eq!((all.len(), all[0][0], all[1][0]), (2, [0, 0, 1], [0, 0, 2]));
    let cap1 = ArmorBudgetConfig {
        max_fragment_bodies: 1,
        ..budget
    };
    assert_eq!(
        find_detached_fragments([0, 0, 0], &triple, &t_state, &cap1),
        vec![all[0].clone()]
    );
}

#[test]
fn field_repairs_weld_hammer_and_patch_arrest() {
    let (budget, tuning) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(4), &budget).unwrap();
    let mut state = ArmorState::new();

    // 1. 补丁锚点拦截撕裂推进
    let anchor = AnchorId(99);
    let expected_seam = |id| ArmorEvent::FieldRepaired {
        target_cell: None,
        target_seam: Some(id),
    };
    assert_eq!(
        repair_apply_patch(SeamId(2), anchor, &mut state),
        expected_seam(SeamId(2))
    );
    state.mark_seam_severed(SeamId(0));
    enqueue_unzip_continuation(&topo, &mut state, SeamId(0));
    let events = step_unzip_queue(&topo, &mut state, &budget);
    assert!(
        state.is_seam_severed(SeamId(1))
            && !state.is_seam_severed(SeamId(2))
            && !state.is_seam_severed(SeamId(3))
    );
    assert!(events.contains(&ArmorEvent::CrackArrested {
        seam_id: SeamId(2),
        anchor_id: anchor
    }));

    // 2. 点焊恢复部分效率并被应力准则读取，且立即移出待撕裂队列
    assert_eq!(
        repair_seam_weld(SeamId(1), 0.65, &mut state, &tuning),
        expected_seam(SeamId(1))
    );
    assert!(!state.is_seam_severed(SeamId(1)) && state.seam_damage_q(SeamId(1)) == 0);
    let eta = state.seam_efficiency_override(SeamId(1)).unwrap();
    assert!((eta - 0.65 * tuning.repair_efficiency_factor).abs() < 1e-6);
    assert!(accumulate_seam_damage(&topo.seams()[1], load_v(0.5), &mut state, &tuning).is_some());
    state.enqueue_unzip(SeamId(3));
    repair_seam_weld(SeamId(3), 0.65, &mut state, &tuning);
    assert!(state.pending_unzip().is_empty());

    // 3. 敲击整形降低 |dent_q|，极小凹陷归零时自动回收条目
    let cell = [0, 0, 0];
    assert_eq!(repair_hammer_dent(cell, &mut state, &tuning), None);
    let dmg = |dent_q, strain_q| CellDamage {
        dent_q,
        strain_q,
        normal_offset: [0.0, 1.0, 0.0],
    };
    state.set_cell_damage(cell, dmg(-200, 80));
    let ev = repair_hammer_dent(cell, &mut state, &tuning);
    assert_eq!(
        ev,
        Some(ArmorEvent::FieldRepaired {
            target_cell: Some(cell),
            target_seam: None
        })
    );
    assert_eq!((state.dent_q(cell), state.strain_q(cell)), (-80, 80));
    state.set_cell_damage(cell, dmg(1, 0));
    assert!(repair_hammer_dent(cell, &mut state, &tuning).is_some());
    assert_eq!(state.cell_damage(cell), None);
}
