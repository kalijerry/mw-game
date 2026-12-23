//! 载具各向异性装甲局部冲量传播、欧拉板屈曲与弹塑性凹陷回映集成测试。
use mw_armor::buckling::{check_strip_buckling, critical_buckling_load, record_strip_buckling};
use mw_armor::dent::{apply_dent_return, compute_offset_normal, DentParams};
use mw_armor::propagate::propagate_impulse;
use mw_armor::{
    compile_topology, ArmorBudgetConfig, ArmorEvent, ArmorState, ArmorTuning, CellInput, StripAxis,
};
use mw_physics::{ArmorMaterialDef, MaterialId, MAX_PLASTIC_DENT_RATIO};

fn steel_cell(cell: [i32; 3], axis: StripAxis, plate_normal: [i8; 3]) -> CellInput {
    CellInput {
        cell,
        material: MaterialId::new("steel").expect("合法材料 ID"),
        axis,
        plate_normal,
        thickness: 1.0,
        armor_def: ArmorMaterialDef::baseline_steel(),
    }
}

fn default_dent_params(k_eff: f32, yield_threshold: f32, hardening_slope: f32) -> DentParams {
    DentParams {
        k_eff,
        yield_threshold,
        hardening_slope,
        max_dent_ratio: MAX_PLASTIC_DENT_RATIO,
        cell_size: 1.0,
    }
}

#[test]
fn buckling_scales_with_inverse_square_of_effective_span() {
    let tuning = ArmorTuning::default();
    let short_inputs: Vec<CellInput> = (0..4)
        .map(|x| steel_cell([x, 0, 0], StripAxis::X, [0, 1, 0]))
        .collect();
    let long_inputs: Vec<CellInput> = (0..8)
        .map(|x| steel_cell([x, 0, 0], StripAxis::X, [0, 1, 0]))
        .collect();

    let short_topo = compile_topology(&short_inputs, &ArmorBudgetConfig::default()).unwrap();
    let long_topo = compile_topology(&long_inputs, &ArmorBudgetConfig::default()).unwrap();
    let short_strip = short_topo
        .strip(short_topo.strip_at([0, 0, 0]).unwrap())
        .unwrap();
    let long_strip = long_topo
        .strip(long_topo.strip_at([0, 0, 0]).unwrap())
        .unwrap();

    let p_short = critical_buckling_load(short_strip, 12.0, 1.0, 0.0, &tuning);
    let p_long = critical_buckling_load(long_strip, 12.0, 1.0, 0.0, &tuning);
    let ratio = p_long / p_short;
    assert!(
        (ratio - 0.25).abs() < 1e-5,
        "跨距翻倍时临界屈曲载荷应降至 1/4，实际比值 {ratio}"
    );
}

#[test]
fn buckling_imperfection_reduction_and_floor() {
    let tuning = ArmorTuning::default();
    let inputs: Vec<CellInput> = (0..4)
        .map(|x| steel_cell([x, 0, 0], StripAxis::X, [0, 1, 0]))
        .collect();
    let topo = compile_topology(&inputs, &ArmorBudgetConfig::default()).unwrap();
    let strip = topo.strip(topo.strip_at([0, 0, 0]).unwrap()).unwrap();

    let intact = critical_buckling_load(strip, 10.0, 1.0, 0.0, &tuning);
    let dented = critical_buckling_load(strip, 10.0, 1.0, 0.30, &tuning);
    let extreme = critical_buckling_load(strip, 10.0, 1.0, 10.0, &tuning);

    assert!(
        dented < intact,
        "存在塑性凹陷的条带临界载荷应严格低于完好条带"
    );
    let expected_floor = intact * tuning.buckling_min_factor;
    assert!(
        (extreme - expected_floor).abs() < 1e-5,
        "折减不应低于 gamma_min 下限"
    );

    // 拉伸不触发屈曲，超压载触发屈曲并产出转嫁载荷与事件。
    let tensile = check_strip_buckling(strip, -50.0, 10.0, 1.0, 0.0, &tuning);
    assert!(!tensile.buckled);
    assert_eq!(tensile.spillover_load, 0.0);

    let overloaded = check_strip_buckling(strip, intact + 7.5, 10.0, 1.0, 0.0, &tuning);
    assert!(overloaded.buckled);
    assert!((overloaded.spillover_load - 7.5).abs() < 1e-4);

    let mut state = ArmorState::new();
    let event = record_strip_buckling(overloaded, &mut state);
    assert!(matches!(
        event,
        Some(ArmorEvent::StripBuckled { strip_id, .. }) if strip_id == strip.id
    ));
    assert!(state.is_strip_buckled(strip.id));
    assert!(record_strip_buckling(overloaded, &mut state).is_none());
}

#[test]
fn dent_return_elastic_plastic_and_hard_clamp() {
    let tuning = ArmorTuning::default();
    let params = default_dent_params(10.0, 2.0, 2.0);
    let mut state = ArmorState::new();

    // 弹性区内载荷：无不可逆凹陷，无事件，侧车保持干净。
    let (elastic, elastic_ev) = apply_dent_return([0, 0, 0], 1.5, params, &mut state, &tuning);
    assert!(!elastic.yielded);
    assert_eq!(elastic.plastic_dent, 0.0);
    assert_eq!(elastic.dent_q, 0);
    assert!(elastic_ev.is_none());
    assert!(state.is_clean());

    // 超屈服载荷：产生负向不可逆塑性凹陷。
    let (plastic, plastic_ev) = apply_dent_return([0, 0, 0], -4.4, params, &mut state, &tuning);
    assert!(plastic.yielded);
    // expected delta = -(4.4 - 2.0) / (10.0 + 2.0) = -0.2
    assert!((plastic.plastic_dent - (-0.2)).abs() < 1e-4);
    assert_eq!(plastic.dent_q, -200);
    assert!((plastic.plastic_strain - 0.2).abs() < 1e-4);
    assert_eq!(
        plastic_ev,
        Some(ArmorEvent::DentChanged {
            cell: [0, 0, 0],
            dent_q: -200,
        })
    );

    // 硬化后原屈服阈值（2.0）但小于新屈服面（2.0 + 2.0 * 0.2 = 2.4）的载荷保持弹性。
    let (hardened, hardened_ev) = apply_dent_return([0, 0, 0], -2.3, params, &mut state, &tuning);
    assert!(!hardened.yielded);
    assert_eq!(hardened.dent_q, -200);
    assert!(hardened_ev.is_none());

    // 超大载荷与超限比例均被硬截断在 [-w_max, +w_max]，且不超过 0.45 * cell_size。
    let over_params = DentParams {
        max_dent_ratio: 0.90,
        ..params
    };
    let (clamped_neg, _) = apply_dent_return([1, 0, 0], -1000.0, over_params, &mut state, &tuning);
    assert!((clamped_neg.plastic_dent + MAX_PLASTIC_DENT_RATIO).abs() < 1e-5);
    assert_eq!(clamped_neg.dent_q, -450);

    let (clamped_pos, _) = apply_dent_return([2, 0, 0], 1000.0, over_params, &mut state, &tuning);
    assert!((clamped_pos.plastic_dent - MAX_PLASTIC_DENT_RATIO).abs() < 1e-5);
    assert_eq!(clamped_pos.dent_q, 450);
}

#[test]
fn offset_normal_matches_right_handed_gradient_and_unit_length() {
    let tuning = ArmorTuning::default();
    let params = default_dent_params(10.0, 1.0, 0.0);
    let mut state = ArmorState::new();

    // 在 (1, 0, 0) 处打下负向凹坑 w^p = -0.2。
    let _ = apply_dent_return([1, 0, 0], -3.0, params, &mut state, &tuning);

    // 水平甲板法线 +Y：在凹坑左侧 (0, 0, 0)，dw/dx = (-0.2 - 0) / 2 = -0.1，
    // n' = normalize((0, 1, 0) - (-0.1, 0, 0)) = normalize((0.1, 1.0, 0.0))，法线朝凹坑内倾斜。
    let n_left = compute_offset_normal([0, 0, 0], [0, 1, 0], 1.0, &state, &tuning);
    let len_left = (n_left[0] * n_left[0] + n_left[1] * n_left[1] + n_left[2] * n_left[2]).sqrt();
    assert!((len_left - 1.0).abs() < 1e-5);
    assert!(n_left[0] > 0.09 && n_left[0] < 0.11);
    assert!(n_left[1] > 0.99);
    assert!(n_left[2].abs() < 1e-6);

    // 凹坑右侧 (2, 0, 0) 法线应镜像偏向 -X。
    let n_right = compute_offset_normal([2, 0, 0], [0, 1, 0], 1.0, &state, &tuning);
    assert!((n_right[0] + n_left[0]).abs() < 1e-5);
    assert!((n_right[1] - n_left[1]).abs() < 1e-5);

    // 底板法线 -Y：向船内凹入时，(0, 0, 0) 处法线同样指向凹坑 (+X, -Y)。
    let n_bottom = compute_offset_normal([0, 0, 0], [0, -1, 0], 1.0, &state, &tuning);
    let len_b =
        (n_bottom[0] * n_bottom[0] + n_bottom[1] * n_bottom[1] + n_bottom[2] * n_bottom[2]).sqrt();
    assert!((len_b - 1.0).abs() < 1e-5);
    assert!(n_bottom[0] > 0.09 && n_bottom[0] < 0.11);
    assert!(n_bottom[1] < -0.99);
}

#[test]
fn propagation_is_anisotropic_bounded_and_deterministic() {
    let tuning = ArmorTuning::default();
    let mut inputs = Vec::new();
    for z in 0..3 {
        for x in 0..6 {
            inputs.push(steel_cell([x, 0, z], StripAxis::X, [0, 1, 0]));
        }
    }
    let topo = compile_topology(&inputs, &ArmorBudgetConfig::default()).unwrap();
    let state = ArmorState::new();
    let impulse = [0.0, -100.0, 0.0];

    let full_budget = ArmorBudgetConfig {
        max_propagation_hops: 8,
        max_visited_edges: 128,
        ..ArmorBudgetConfig::default()
    };
    let out_a = propagate_impulse([2, 0, 1], impulse, &topo, &state, &full_budget, &tuning);
    let out_b = propagate_impulse([2, 0, 1], impulse, &topo, &state, &full_budget, &tuning);
    assert_eq!(out_a, out_b, "同输入连续重跑必须逐字段完全一致");

    // 沿条带主轴 X 邻格分得载荷应显著大于跨接缝 Z 邻格。
    let along_mag = out_a.cell_loads[&[3, 0, 1]][1].abs();
    let across_mag = out_a.cell_loads[&[2, 0, 2]][1].abs();
    assert!(
        along_mag > across_mag * 3.0,
        "沿条载荷 {along_mag} 应显著大于跨缝载荷 {across_mag}"
    );

    // 跳数预算严格截断且不 panic。
    let hop_budget = ArmorBudgetConfig {
        max_propagation_hops: 1,
        max_visited_edges: 128,
        ..ArmorBudgetConfig::default()
    };
    let hop_out = propagate_impulse([0, 0, 1], impulse, &topo, &state, &hop_budget, &tuning);
    assert!(hop_out.truncated);
    assert!(hop_out.cell_loads.contains_key(&[1, 0, 1]));
    assert!(!hop_out.cell_loads.contains_key(&[2, 0, 1]));

    // 边数预算严格截断且不 panic。
    let edge_budget = ArmorBudgetConfig {
        max_propagation_hops: 8,
        max_visited_edges: 2,
        ..ArmorBudgetConfig::default()
    };
    let edge_out = propagate_impulse([2, 0, 1], impulse, &topo, &state, &edge_budget, &tuning);
    assert!(edge_out.truncated);
    assert!(edge_out.visited_edges <= 2);

    // 断开接缝应阻断跨缝传播。
    let mut severed_state = ArmorState::new();
    for seam in topo.seams() {
        severed_state.mark_seam_severed(seam.id);
    }
    let severed_out = propagate_impulse(
        [2, 0, 1],
        impulse,
        &topo,
        &severed_state,
        &full_budget,
        &tuning,
    );
    assert!(!severed_out.cell_loads.contains_key(&[2, 0, 0]));
    assert!(!severed_out.cell_loads.contains_key(&[2, 0, 2]));
    assert!(severed_out.cell_loads.contains_key(&[3, 0, 1]));
}

#[test]
fn propagation_handles_anchors_and_extreme_coords() {
    let tuning = ArmorTuning::default();
    let mut inputs = Vec::new();
    for x in 0..4 {
        inputs.push(steel_cell([x, 0, 0], StripAxis::X, [0, 1, 0]));
    }
    inputs.push(steel_cell([2, 1, 0], StripAxis::Z, [0, 1, 0]));
    let topo = compile_topology(&inputs, &ArmorBudgetConfig::default()).unwrap();
    let state = ArmorState::new();
    let out = propagate_impulse(
        [2, 0, 0],
        [0.0, -50.0, 0.0],
        &topo,
        &state,
        &ArmorBudgetConfig::default(),
        &tuning,
    );
    assert!(out.cell_loads.contains_key(&[2, 1, 0]));

    // 极端坐标边缘差分不溢出不 panic。
    let n = compute_offset_normal([i32::MAX, 0, 0], [0, 1, 0], 1.0, &state, &tuning);
    assert_eq!(n, [0.0, 1.0, 0.0]);
}
