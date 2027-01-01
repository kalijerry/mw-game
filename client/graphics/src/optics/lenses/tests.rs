//! 光学镜头预设、15 种镜组拓扑与畸变/鱼眼理论映射单元测试。

use super::*;
use std::collections::BTreeSet;

#[test]
fn nineteen_presets_and_fifteen_designs_are_unique_and_neutral_by_default() {
    assert_eq!(PRESETS.len(), 19);
    let mut codes = BTreeSet::new();
    for (idx, preset) in PRESETS.iter().enumerate() {
        assert_eq!(preset.id as usize, idx);
        assert!(codes.insert(preset.code), "duplicate code {}", preset.code);
    }
    assert_eq!(OpticalDesign::ALL.len(), 15);
    for (idx, design) in OpticalDesign::ALL.iter().enumerate() {
        assert_eq!(OpticalDesign::from_index(idx as u8), *design);
        assert_eq!(design_defaults(*design).design, *design);
    }
    assert!(!OpticalLens::default().warp_active());
}

#[test]
fn barrel_pincushion_and_mustache_curves_match_theory() {
    let r = |k1, k2, k3| ResolvedLens {
        k1,
        k2,
        k3,
        lateral_ca: 0.0,
        fisheye: FisheyeKind::None,
        soft_focus: 0.0,
        swirl: 0.0,
        apodization: 0.0,
        cat_eye: 0.0,
        squeeze_x: 1.0,
        blades: 9,
        coating: LensCoating::MultiNeutral,
        tint: [1.0; 3],
    };
    let aspect = 1.0;
    let tan_half = 0.6;
    // 桶形：未缩放前边角采样半径大于输入半径。
    assert!(warp_math::radial_factor(1.0, -0.25, 0.0, 0.0) > 1.2);
    // 枕形：边角采样半径小于输入半径。
    assert!(warp_math::radial_factor(1.0, 0.25, 0.0, 0.0) < 0.8);
    let barrel_uv = warp_uv(
        [0.9, 0.5],
        aspect,
        tan_half,
        &r(-0.25, 0.0, 0.0),
        FisheyeCrop::FillCorners,
        0.0,
    )
    .unwrap();
    let pin_uv = warp_uv(
        [0.9, 0.5],
        aspect,
        tan_half,
        &r(0.25, 0.0, 0.0),
        FisheyeCrop::FillCorners,
        0.0,
    )
    .unwrap();
    assert!(barrel_uv[0] < 0.9 && pin_uv[0] < 0.9);
    // 波浪畸变在中段呈桶形 (>1)，外侧呈枕形 (<1)。
    let mid = warp_math::radial_factor(0.25, -0.26, 0.20, 0.0);
    let outer = warp_math::radial_factor(1.69, -0.26, 0.20, 0.0);
    assert!(mid > 1.0 && outer < 1.0, "mid={mid} outer={outer}");
}

#[test]
fn fisheye_crops_and_projection_magnification_match_theory() {
    let fish = |fisheye| ResolvedLens {
        k1: 0.0,
        k2: 0.0,
        k3: 0.0,
        lateral_ca: 0.0,
        fisheye,
        soft_focus: 0.0,
        swirl: 0.0,
        apodization: 0.0,
        cat_eye: 0.0,
        squeeze_x: 1.0,
        blades: 7,
        coating: LensCoating::MultiNeutral,
        tint: [1.0; 3],
    };
    let eq = fish(FisheyeKind::Equidistant);
    let ortho = fish(FisheyeKind::Orthographic);
    let corner_eq = warp_uv([1.0, 1.0], 1.5, 0.65, &eq, FisheyeCrop::FillCorners, 0.0).unwrap();
    assert!((corner_eq[0] - 1.0).abs() < 1e-4 && (corner_eq[1] - 1.0).abs() < 1e-4);

    let edge_ortho = warp_uv([1.0, 0.5], 1.5, 0.65, &ortho, FisheyeCrop::MatchWidth, 0.0).unwrap();
    assert!((edge_ortho[0] - 1.0).abs() < 1e-4 && (edge_ortho[1] - 0.5).abs() < 1e-4);
    assert!(warp_uv([1.0, 1.0], 1.5, 0.65, &ortho, FisheyeCrop::MatchWidth, 0.0).is_none());

    // 正射投影中心采样半径小于等距投影（即正射中心放大更强）。
    let center_eq = warp_uv([0.6, 0.5], 1.5, 0.65, &eq, FisheyeCrop::FillCorners, 0.0).unwrap();
    let center_ortho =
        warp_uv([0.6, 0.5], 1.5, 0.65, &ortho, FisheyeCrop::FillCorners, 0.0).unwrap();
    assert!(
        center_ortho[0] < center_eq[0],
        "ortho={} eq={}",
        center_ortho[0],
        center_eq[0]
    );
}
