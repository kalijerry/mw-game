use super::super::{Case, PageUse, Sample};
use super::*;
use mw_graphics::voxel::pack::Tier;

fn budget_for(samples: Vec<Sample>) -> String {
    let series = Series {
        station: "live",
        title: "玩家当前位置",
        case: Case::new([2560, 1440], Tier::High, 1., false),
        drawn_chunks: 0,
        draw_calls: 0,
        samples_per_pixel: 1,
        counts: Vec::new(),
        memory: Default::default(),
        pages: [PageUse::default(); 2],
        rounds: vec![samples],
    };
    let mut out = String::new();
    budget(&mut out, &[series]);
    out
}

#[test]
fn budget_steps_are_added_within_a_frame_before_ranking() {
    // 两张阴影图错开重画：每帧合计都是 3，分别取最慢再相加会得到 6。
    let frame = |near, far| Sample {
        gpu_ms: Some(5.),
        passes: vec![("shadow", near), ("shadow_far", far)],
        ..Sample::default()
    };
    let out = budget_for(vec![frame(3., 0.), frame(0., 3.)]);
    assert!(out.contains("| 5.00 / 5.00 | 3.00 / 3.00 | — |"), "{out}");
}

#[test]
fn budget_counts_each_water_step_once_and_keeps_unknown_steps() {
    let water = ["waves", "planar", "water", "glass", "translucent"];
    let mut passes: Vec<_> = water.into_iter().map(|name| (name, 3.)).collect();
    passes.extend([("air", 1.), ("extra", 7.)]);
    let out = budget_for(vec![Sample {
        gpu_ms: Some(23.),
        passes,
        ..Sample::default()
    }]);
    assert!(out.contains("| 15.00 / 15.00 | 1.00 / 1.00 |"), "{out}");
    assert!(out.ends_with("| 7.00 / 7.00 |\n"), "{out}");
}
