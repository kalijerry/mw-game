//! 全高度瓦片在近空、极远和大世界坐标的误差与预算约束。

use mw_horizon::orbit::{plan, plan_with, Coverage, Node, View};

type Coord = i64;
const ROOT: Coord = 1 << 25;

fn camera() -> View {
    let pitch = 26_f32.to_radians();
    View {
        center: [0, 0],
        height: 100_000.,
        forward: [0., -pitch.sin(), pitch.cos()],
        size: [1920, 1080],
        fov_y: 70_f32.to_radians(),
        pixels: 2.,
    }
}

fn step(nodes: &[Node], at: [Coord; 2]) -> Coord {
    let [x, z] = at;
    let mut current = nodes[..16]
        .iter()
        .find(|n| (0..ROOT).contains(&(x - n.origin[0])) && (0..ROOT).contains(&(z - n.origin[1])))
        .expect("应有覆盖该处的根节点");
    while current.first_child > 0 && current.first_child as usize + 4 <= nodes.len() {
        let side = 16 << current.level;
        let dx = usize::from(x >= current.origin[0] + side);
        let dz = usize::from(z >= current.origin[1] + side);
        current = &nodes[current.first_child as usize + dx + dz * 2];
    }
    1 << current.level
}

#[test]
fn budgets_keep_roots_and_complete_sibling_groups() {
    let full = plan(camera(), 3584);
    assert!(plan(camera(), 15).is_empty());
    assert!(full.len() <= 3584);
    for (i, n) in full.iter().enumerate() {
        let width = 32 << n.level;
        assert_eq!(n.origin.map(|c| c.rem_euclid(width)), [0, 0]);
        if i < 16 {
            assert_eq!(n.level, 20);
            let j = i as Coord;
            assert_eq!(n.origin, [(j % 4 - 2) * ROOT, (j / 4 - 2) * ROOT]);
        }
        if n.first_child == 0 {
            continue;
        }
        let start = n.first_child as usize;
        assert!(start > i && start + 4 <= full.len());
        for (j, child) in full[start..start + 4].iter().enumerate() {
            assert_eq!(child.level + 1, n.level);
            let [x, z] = n.origin;
            let s = width / 2;
            assert_eq!(
                child.origin,
                [x + j as Coord % 2 * s, z + j as Coord / 2 * s]
            );
        }
    }
    for limit in [16, 19, 20, 91, 512, 1599] {
        let prefix = plan(camera(), limit);
        assert_eq!(prefix.len(), limit / 4 * 4);
        for (a, b) in prefix.iter().zip(&full) {
            assert_eq!((a.origin, a.level), (b.origin, b.level));
            assert!(a.first_child == b.first_child || b.first_child as usize >= prefix.len());
        }
        assert_eq!(
            step(&prefix, [0, 204_000]),
            step(&full[..prefix.len()], [0, 204_000])
        );
    }
}

#[test]
fn pitch_zoom_and_turn_spend_precision_on_the_visible_ground() {
    let mut v = camera();
    let forward = plan(v, 3584);
    // 十万格高，中心到地面约 22.7 万格，焦距约 771 像素，512 格约 1.73 像素。
    let middle = step(&forward, [0, 204_000]);
    assert!(middle <= 512);
    assert!(step(&forward[..512], [0, 100_000]) <= 1024);
    assert!(step(&forward, [0, 5_000_000]) > middle);
    let behind = step(&forward, [0, -204_000]);
    assert!(behind > middle && behind <= 8192);
    eprintln!(
        "十万格俯视共 {} 张，中心步长 {middle}，背面步长 {behind}",
        forward.len()
    );
    v.forward[2] *= -1.;
    let backward = plan(v, 3584);
    assert!(step(&backward, [0, -204_000]) <= 512);
    v.fov_y *= 0.35;
    assert!(step(&plan(v, 3584), [0, -204_000]) < middle);
    v.fov_y = camera().fov_y;
    v.forward = [0., 1., 0.];
    let up = plan(v, 3584);
    assert!(up.len() < forward.len());
    assert!(step(&up, [0, 204_000]) <= 8192);
    v.forward = [0., -1., 0.];
    v.size = [3440, 1440];
    let down = plan(v, 3584);
    assert!(step(&down, [45_000, 0]) <= 256);
    v.height = 10_000.;
    assert!(step(&plan(v, 3584), [0, 0]) < step(&down, [0, 0]));
}

#[test]
fn negative_half_open_edges_and_large_integer_translation() {
    let mut v = camera();
    v.center = [-ROOT / 2 - 1, -ROOT / 2];
    let near = plan(v, 1024);
    assert_eq!(near[0].origin, [-3 * ROOT, -2 * ROOT]);
    let shift = 1 << 36;
    v.center[0] -= shift;
    v.center[1] += shift;
    let far = plan(v, 1024);
    assert_eq!(near.len(), far.len());
    for (mut a, b) in near.into_iter().zip(far) {
        a.origin[0] -= shift;
        a.origin[1] += shift;
        assert_eq!(a, b);
    }
}

#[test]
fn ground_climb_and_descent_prioritize_visible_relief() {
    let mut v = camera();
    for h in [0., 128., 1024., 4096., 6144., 8192., 32000.] {
        v.height = h;
        let z = (h * 2.).max(8192.);
        v.forward = [0., -h / z, 1.];
        let pages = plan(v, 768);
        let front = step(&pages, [0, z as Coord]);
        assert!(front <= z as Coord / 16, "高度 {h} 步长 {front}");
        assert!(front < step(&pages, [0, -(z as Coord)]));
        assert_eq!(pages, plan(v, 768));
    }
}

#[test]
fn zoom_spends_early_batches_on_the_center_then_releases_them() {
    let mut v = camera();
    v.height = 32.;
    v.forward = [0., 0., 1.];
    let normal = plan(v, 768);
    let original = v.fov_y;
    v.fov_y = 30_f32.to_radians();
    let focused = plan(v, 768);
    let cost = |pages: &[Node]| -> Coord {
        [3072, 4096, 6144, 8192, 12288, 16384, 24576, 32768]
            .into_iter()
            .map(|z| step(pages, [0, z]))
            .sum()
    };
    // 同样的瓦片总数和早期上传量，比较视线中央覆盖的地表列宽。
    for n in [512, 768] {
        assert!(cost(&focused[..n]) < cost(&normal[..n]));
    }
    v.fov_y = original;
    assert_eq!(normal, plan(v, 768));
}

#[test]
fn overscan_keeps_the_edge_and_cruise_skips_unit_steps() {
    let mut v = camera();
    v.forward = [0., -1., 0.];
    v.size = [500; 2];
    let mut coverage = Coverage {
        overscan: 1.,
        fast: false,
    };
    let narrow = plan_with(v, 3584, coverage);
    coverage.overscan = 1.5;
    let wide = plan_with(v, 3584, coverage);
    // 35 度半视角在十万格高度覆盖至 70021 格，外扩后覆盖至 105031。
    // 取起点 98304 的独立瓦片，避免跨过原视锥边缘的同一父页同时细化两个样点。
    assert_eq!(step(&narrow, [100_000, 0]), 1024);
    assert_eq!(step(&wide, [100_000, 0]), 512);

    v.height = 5.;
    v.size = [64, 4096];
    v.forward = [0., 0., 1.];
    v.fov_y = 0.1;
    let slow = plan_with(v, 3584, coverage);
    assert!(slow.iter().any(|n| n.level == 0));
    coverage.fast = true;
    let fast = plan_with(v, 3584, coverage);
    assert!(fast.iter().all(|n| n.level > 0));
    assert!(fast.iter().any(|n| n.level == 1));
}
