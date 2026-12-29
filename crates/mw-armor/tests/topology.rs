//! 载具各向异性装甲拓扑编译器与稀疏侧车集成测试。
use mw_armor::{
    compile_topology, AnchorKind, ArmorBudgetConfig, ArmorError, ArmorState, CellDamage, CellInput,
    SeamId, StripAxis,
};
use mw_physics::{ArmorMaterialDef, MaterialId};

fn steel_cell(cell: [i32; 3], axis: StripAxis, plate_normal: [i8; 3], material: &str) -> CellInput {
    CellInput {
        cell,
        material: MaterialId::new(material).expect("合法材料 ID"),
        axis,
        plate_normal,
        thickness: 1.0,
        armor_def: ArmorMaterialDef::baseline_steel(),
    }
}

#[test]
fn coaxial_strips_and_parallel_seams() {
    let mut inputs = Vec::new();
    // 两条沿 X 轴延伸、横向在 Z 方向相邻的平行条带（各 4 格）
    for x in 0..4 {
        inputs.push(steel_cell([x, 0, 0], StripAxis::X, [0, 1, 0], "steel"));
        inputs.push(steel_cell([x, 0, 1], StripAxis::X, [0, 1, 0], "steel"));
    }
    // 同一条线上断开一格（x = 6）应编译为独立条带
    inputs.push(steel_cell([6, 0, 0], StripAxis::X, [0, 1, 0], "steel"));

    let topo = compile_topology(&inputs, &ArmorBudgetConfig::default()).expect("拓扑编译应成功");
    assert_eq!(topo.strips().len(), 3);
    assert_eq!(topo.cell_count(), 9);
    assert_eq!(topo.seams().len(), 4);
    assert!(topo.anchors().is_empty());

    let s0 = topo.strip(topo.strip_at([0, 0, 0]).unwrap()).unwrap();
    let s1 = topo.strip(topo.strip_at([0, 0, 1]).unwrap()).unwrap();
    let s2 = topo.strip(topo.strip_at([6, 0, 0]).unwrap()).unwrap();
    assert_eq!(s0.cells.len(), 4);
    assert_eq!(s1.cells.len(), 4);
    assert_eq!(s2.cells.len(), 1);
    assert!((s0.effective_span - 4.0).abs() < 1e-6);
    assert!((s1.effective_span - 4.0).abs() < 1e-6);

    for seam in topo.seams() {
        assert_eq!(seam.axis, StripAxis::X);
        assert!(!seam.is_arrested);
        assert!((seam.thickness - 1.0).abs() < 1e-6);
        assert!((seam.efficiency - 0.65).abs() < 1e-6);
    }
}

#[test]
fn orthogonal_cross_ply_auto_generates_arrest_anchors() {
    let mut inputs = Vec::new();
    // 下层 y=0：两根沿 X 轴的平行条带（0°），共 4×2 格
    for z in 0..2 {
        for x in 0..4 {
            inputs.push(steel_cell([x, 0, z], StripAxis::X, [0, 1, 0], "steel"));
        }
    }
    // 上层 y=1：无需任何专用肋骨方块，正交沿 Z 轴叠放一层（90°）覆盖 x=2
    for z in 0..2 {
        inputs.push(steel_cell([2, 1, z], StripAxis::Z, [0, 1, 0], "steel"));
    }

    let topo = compile_topology(&inputs, &ArmorBudgetConfig::default()).expect("叠层编译应成功");
    assert_eq!(topo.anchors().len(), 2);
    for anchor in topo.anchors() {
        assert_eq!(anchor.kind, AnchorKind::CrossPly);
    }

    let bottom_strip = topo.strip(topo.strip_at([0, 0, 0]).unwrap()).unwrap();
    assert_eq!(bottom_strip.anchor_ids.len(), 1);
    // x=2（中心 2.5）将 [0, 4] 切分为 [0, 2.5] 与 [2.5, 4]，最长无支撑跨距为 2.5 < 4.0
    assert!((bottom_strip.effective_span - 2.5).abs() < 1e-6);

    // 接触到正交叠层的接缝自动标记为止裂边界，远处接缝保持可撕裂
    let arrested_count = topo.seams().iter().filter(|s| s.is_arrested).count();
    let free_count = topo.seams().iter().filter(|s| !s.is_arrested).count();
    assert_eq!(arrested_count, 1);
    assert_eq!(free_count, 3);
}

#[test]
fn intersecting_plate_shortens_effective_span() {
    let mut inputs = Vec::new();
    // 水平甲板条带沿 X 轴共 6 格（y=0, z=0）
    for x in 0..6 {
        inputs.push(steel_cell([x, 0, 0], StripAxis::X, [0, 1, 0], "steel"));
    }
    // 垂直舱壁板材法线沿 X 轴（与甲板法线 Y 正交），在 x=3 下方 y=-1 接触
    inputs.push(steel_cell([3, -1, 0], StripAxis::Z, [1, 0, 0], "steel"));

    let topo =
        compile_topology(&inputs, &ArmorBudgetConfig::default()).expect("相交板材编译应成功");
    assert_eq!(topo.anchors().len(), 1);
    assert_eq!(topo.anchors()[0].kind, AnchorKind::IntersectingPlate);

    let deck = topo.strip(topo.strip_at([0, 0, 0]).unwrap()).unwrap();
    // 无支撑跨距原为 6.0，被 x=3 处（中心 3.5）舱壁切分后最大跨距为 3.5
    assert!((deck.effective_span - 3.5).abs() < 1e-6);
    assert!(deck.effective_span < 6.0);
}

#[test]
fn shuffled_inputs_produce_identical_topology() {
    let mut base = Vec::new();
    for z in 0..3 {
        for x in 0..5 {
            base.push(steel_cell([x, 0, z], StripAxis::X, [0, 1, 0], "steel"));
        }
    }
    for z in 0..3 {
        base.push(steel_cell([1, 1, z], StripAxis::Z, [0, 1, 0], "steel"));
        base.push(steel_cell([3, -1, z], StripAxis::Z, [1, 0, 0], "steel"));
    }

    let expected = compile_topology(&base, &ArmorBudgetConfig::default()).unwrap();

    // 逆序
    let mut rev = base.clone();
    rev.reverse();
    assert_eq!(
        compile_topology(&rev, &ArmorBudgetConfig::default()).unwrap(),
        expected
    );

    // 确定性伪随机置换
    let mut perm = base.clone();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    for i in (1..perm.len()).rev() {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let j = (seed >> 33) as usize % (i + 1);
        perm.swap(i, j);
    }
    assert_eq!(
        compile_topology(&perm, &ArmorBudgetConfig::default()).unwrap(),
        expected
    );
}

#[test]
fn rejects_invalid_inputs_and_budget_overflow() {
    let cell = steel_cell([0, 0, 0], StripAxis::X, [0, 1, 0], "steel");
    let dup = compile_topology(&[cell.clone(), cell.clone()], &ArmorBudgetConfig::default());
    assert_eq!(dup, Err(ArmorError::DuplicateCell([0, 0, 0])));

    let tiny_budget = ArmorBudgetConfig {
        max_vehicle_cells: 1,
        ..ArmorBudgetConfig::default()
    };
    let c2 = steel_cell([1, 0, 0], StripAxis::X, [0, 1, 0], "steel");
    assert!(matches!(
        compile_topology(&[cell, c2], &tiny_budget),
        Err(ArmorError::CellBudgetExceeded {
            actual: 2,
            limit: 1
        })
    ));

    let bad_axis = steel_cell([0, 0, 0], StripAxis::Y, [0, 1, 0], "steel");
    assert!(matches!(
        compile_topology(&[bad_axis], &ArmorBudgetConfig::default()),
        Err(ArmorError::InvalidInput(_))
    ));

    let bad_normal = steel_cell([0, 0, 0], StripAxis::X, [1, 1, 0], "steel");
    assert!(matches!(
        compile_topology(&[bad_normal], &ArmorBudgetConfig::default()),
        Err(ArmorError::InvalidInput(_))
    ));
}

#[test]
fn sparse_state_dormancy_and_zero_reclamation() {
    let mut state = ArmorState::new();
    assert!(!state.is_active());
    assert!(state.is_clean());
    assert_eq!(state.rev(), 0);

    state.set_cell_damage(
        [1, 0, 2],
        CellDamage {
            dent_q: -120,
            strain_q: 40,
            normal_offset: [0.0, 1.0, 0.0],
        },
    );
    assert!(state.is_active());
    assert_eq!(state.damaged_cell_count(), 1);
    assert_eq!(state.dent_q([1, 0, 2]), -120);
    assert_eq!(state.dirty_cells().len(), 1);

    state.set_cell_damage([1, 0, 2], CellDamage::default());
    assert_eq!(state.damaged_cell_count(), 0);
    assert!(state.is_clean());

    state.mark_seam_severed(SeamId(3));
    assert!(state.is_seam_severed(SeamId(3)));
    assert_eq!(state.severed_seam_count(), 1);
    state.clear_dirty();
    assert!(state.dirty_cells().is_empty());
    assert!(state.dirty_seams().is_empty());
}

#[test]
fn default_budget_accepts_large_plating_with_canonical_seam_order() {
    let budget = ArmorBudgetConfig::default();
    assert!(budget.max_vehicle_cells >= 100_000);
    // 负向横轴也应只产生一条接缝，编号与字典序一致。
    let mut input = Vec::new();
    for x in (0..64).rev() {
        for z in (0..65).rev() {
            input.push(steel_cell([x, 0, z], StripAxis::X, [0, -1, 0], "steel"));
        }
    }
    let topology = compile_topology(&input, &budget).unwrap();
    assert_eq!(topology.cell_count(), 64 * 65);
    assert_eq!(topology.seams().len(), 64 * 64);
    for (id, seam) in topology.seams().iter().enumerate() {
        let x = (id / 64) as i32;
        let z = (id % 64) as i32;
        assert_eq!(seam.id, SeamId(id as u32));
        assert_eq!(seam.cell_a, [x, 0, z]);
        assert_eq!(seam.cell_b, [x, 0, z + 1]);
    }
}
