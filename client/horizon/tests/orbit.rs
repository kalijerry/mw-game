//! 高空瓦片在近空、极远和大世界坐标的误差与预算约束。

use mw_horizon::orbit::{plan, Node, View};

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
