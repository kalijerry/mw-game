//! `mw-horizon` 纯 CPU 公开接口接线测试：边界条件、确定性、高 64 位坐标与着色器拼装。
//!
//! `mirror` 为私有模块且无纯 CPU 公开导出，仅由带图形设备的用例覆盖。

use mw_horizon::orbit::{plan, Node, View};
use mw_horizon::{ring_center, source, Aerial, Bed, Cell, Detail, Feed, Field, RingSampler, Tree};
use mw_horizon::{CELL, ID, REACH, SIZE};

type Coord = i64;

const ROOT_WIDTH: Coord = 32 << 20;
const HIGH_COORD: Coord = 1 << 42;
const TREE_BITS_MASK: u32 = (1 << 29) - 1;

fn base_view(center: [Coord; 2]) -> View {
    View {
        center,
        height: 80_000.0,
        forward: [0.0, -0.5, 0.866_025_4],
        size: [1280, 720],
        fov_y: 65.0_f32.to_radians(),
        pixels: 2.0,
    }
}

fn assert_all_unsplit_roots(nodes: &[Node]) {
    assert_eq!(nodes.len(), 16);
    for (i, node) in nodes.iter().enumerate() {
        assert_eq!(node.level, 20, "root {i} level");
        assert_eq!(node.first_child, 0, "root {i} should stay unsplit");
        assert_eq!(node.origin.map(|c| c.rem_euclid(ROOT_WIDTH)), [0, 0]);
    }
}

#[test]
fn defaults_feed_and_aerial_wiring() {
    assert_eq!(ID, "far-horizon");
    let detail = Detail::default();
    assert!(detail.reach > 0.0 && detail.reach < REACH);
    assert_eq!(detail.coarse, 0);
    assert!(detail.steps > 0);

    let feed = Feed::default();
    let other = feed.clone();
    {
        let inbox = feed.borrow();
        assert!(inbox.field.is_none() && inbox.rings.is_none() && inbox.aerial.is_none());
        assert!(inbox.aerial_height.is_none() && inbox.floor.is_none());
    }
    let aerial = Aerial {
        origin: [HIGH_COORD, -HIGH_COORD],
        links: vec![1; 16],
        tiles: vec![(0, vec![[10, 20, 30, 40]; 34 * 34])],
    };
    let mut inbox = feed.borrow_mut();
    inbox.aerial = Some(aerial);
    inbox.aerial_height = Some(12_345.0);
    inbox.floor = Some(-32.0);
    inbox.detail = detail;
    drop(inbox);

    let mut taken = other.borrow_mut();
    let got = taken.aerial.take().expect("shared feed aerial");
    assert_eq!(got.origin, [HIGH_COORD, -HIGH_COORD]);
    assert_eq!((got.links.len(), got.tiles.len()), (16, 1));
    assert_eq!((got.tiles[0].0, got.tiles[0].1.len()), (0, 34 * 34));
    assert_eq!(
        (taken.aerial_height, taken.floor),
        (Some(12_345.0), Some(-32.0))
    );
}

#[test]
fn source_shader_assembly_respects_samples_and_early_depth() {
    let single = source(1, false);
    assert_eq!(single, source(1, false), "source must be deterministic");
    assert!(single.contains("texture_depth_2d"));
    assert!(!single.contains("texture_depth_multisampled_2d"));
    assert!(!single.contains("@early_depth_test(greater_equal)"));
    for entry in ["fn corner(", "fn corner_top(", "fn far_top("] {
        assert!(single.contains(entry), "missing {entry}");
    }
    assert!(source(4, false).contains("texture_depth_multisampled_2d"));
    let early = source(1, true);
    let marker = early
        .find("@early_depth_test(greater_equal)")
        .expect("early");
    assert!(marker < early.find("fn far_top(").expect("far_top"));
}

#[test]
fn orbit_invalid_cameras_and_limits_return_safe_roots() {
    let valid = base_view([0, 0]);
    for limit in [0, 1, 15] {
        assert!(plan(valid, limit).is_empty(), "limit {limit}");
    }
    assert_all_unsplit_roots(&plan(valid, 16));

    let cases: [fn(&mut View); 8] = [
        |v| v.size = [0, 720],
        |v| v.size = [1280, 0],
        |v| v.height = f32::NAN,
        |v| v.height = f32::INFINITY,
        |v| v.fov_y = 0.0,
        |v| v.fov_y = -0.5,
        |v| v.fov_y = std::f32::consts::PI,
        |v| v.forward = [0.0; 3],
    ];
    for apply in cases {
        let mut view = valid;
        apply(&mut view);
        assert_all_unsplit_roots(&plan(view, 128));
    }
}

#[test]
fn orbit_determinism_and_extreme_coord_clamping() {
    let view = View {
        height: -10.0,
        pixels: 0.0,
        ..base_view([HIGH_COORD, -HIGH_COORD])
    };
    let a = plan(view, 256);
    assert_eq!(a, plan(view, 256));
    assert!((16..=256).contains(&a.len()) && (a.len() - 16).is_multiple_of(4));
    for (idx, node) in a.iter().enumerate() {
        if node.first_child != 0 {
            let first = node.first_child as usize;
            assert!(first > idx && first + 4 <= a.len());
        }
    }
    for extreme in [
        [Coord::MAX, Coord::MIN],
        [Coord::MIN, Coord::MAX],
        [Coord::MAX - 7, Coord::MIN + 7],
    ] {
        let nodes = plan(base_view(extreme), 64);
        assert!((16..=64).contains(&nodes.len()));
        for root in &nodes[..16] {
            assert_eq!(root.level, 20);
            assert_eq!(root.origin.map(|c| c.rem_euclid(ROOT_WIDTH)), [0, 0]);
        }
    }
}

#[test]
fn ring_center_and_sampler_boundaries_at_high_coords() {
    assert_eq!(ring_center([0, 0]), [0, 0]);
    assert_eq!(ring_center([511, -512]), [0, 0]);
    assert_eq!(ring_center([512, -513]), [1024, -1024]);
    let hi = [HIGH_COORD, -HIGH_COORD];
    assert_eq!(ring_center([HIGH_COORD + 511, -HIGH_COORD - 512]), hi);
    assert_eq!(
        ring_center([Coord::MAX, Coord::MIN]).map(|c| c.rem_euclid(1024)),
        [0, 0]
    );

    let mut sampler = RingSampler::default();
    let expired = sampler.sample(hi, || true, |_, _| panic!("expired must not run"));
    assert!(expired.is_none());

    let mut calls = 0usize;
    let first = sampler.sample(
        hi,
        || false,
        |x, z| {
            calls += 1;
            let wet = (x ^ z).rem_euclid(17) == 0;
            (
                if wet { 0.0 } else { 42.5 },
                (!wet).then_some([20, 80, 140]),
            )
        },
    );
    assert!(first.is_some() && calls == 3 * 160 * 160);

    // 同一 ring_center 内偏移应完全复用缓存，不触发新取样。
    calls = 0;
    let same = sampler.sample(
        [HIGH_COORD + 511, -HIGH_COORD - 512],
        || false,
        |_, _| {
            calls += 1;
            (0.0, None)
        },
    );
    assert!(same.is_some() && calls == 0);

    // 跨过 1024 边界只补齐新进入的条带。
    calls = 0;
    let shifted = sampler.sample(
        [HIGH_COORD + 1024, -HIGH_COORD],
        || false,
        |x, _| {
            calls += 1;
            assert!(x > HIGH_COORD);
            (12.0, Some([60, 70, 80]))
        },
    );
    assert!(shifted.is_some() && calls == (16 + 4 + 1) * 160);
}

#[test]
fn field_origin_alignment_at_high_and_negative_coords() {
    let cell = Coord::from(CELL);
    let half = (SIZE as Coord / 2) * cell;
    for center in [
        [0, 0],
        [1, -1],
        [cell - 1, -cell],
        [HIGH_COORD + 3, -HIGH_COORD - 5],
    ] {
        let origin = Field::origin_around(center);
        assert_eq!(origin.map(|c| c.rem_euclid(cell)), [0, 0]);
        for axis in 0..2 {
            assert_eq!(origin[axis], center[axis].div_euclid(cell) * cell - half);
        }
    }
}

#[test]
fn field_bounds_tree_clamping_water_and_determinism() {
    let origin = Field::origin_around([HIGH_COORD, -HIGH_COORD]);
    let column = |x: Coord, z: Coord| {
        let gx = (x - origin[0]).div_euclid(Coord::from(CELL));
        let gz = (z - origin[1]).div_euclid(Coord::from(CELL));
        let water = (gx < 4 && gz < 4).then_some(Bed {
            depth: 5,
            color: [10, 30, 50],
            // 超过 0..=3 的 tone 按低 2 位折叠，不得污染高位的树编码。
            tone: 6,
        });
        let tree = (gx == 10 && gz == 10).then_some(Tree {
            rise: 200,
            thick: 99,
            pointed: true,
            nudge: [true, true],
            color: [255, 255, 255],
        });
        Cell {
            top: if water.is_some() { 64.0 } else { 10.0 },
            color: [100, 120, 140],
            water,
            tree,
        }
    };

    let field = Field::build(origin, column);
    let again = Field::build(origin, column);
    assert_eq!(field.origin, origin);
    assert_eq!(field.wet, 16.0 * (CELL * CELL) as f32);
    assert_eq!((field.wet, &field.bounds), (again.wet, &again.bounds));

    // 树编码仅占低 29 位，高 3 位水色标记在写入 Field 后必须清零。
    let tree_idx = 10 * SIZE + 10;
    assert_eq!((field.trees[tree_idx], field.trees[0]), (TREE_BITS_MASK, 0));
    assert_eq!((field.colors[0][3], field.beds[0]), (0, [10, 30, 50, 5]));
    assert_eq!(
        (field.colors[tree_idx][3], field.beds[tree_idx]),
        (255, [0; 4])
    );
    assert!(field.waters[0][3] > 0);
    assert_eq!(field.waters[SIZE * SIZE - 1], [0; 4]);

    // 金字塔层数与单调上界：每层边长减半且等于 2×2 子格最大值。
    assert_eq!(field.bounds.len(), 11);
    for (level, layer) in field.bounds.iter().enumerate() {
        let side = SIZE >> level;
        assert_eq!(layer.len(), side * side, "bounds level {level}");
    }
    for level in 1..field.bounds.len() {
        let cs = SIZE >> (level - 1);
        let ps = SIZE >> level;
        let (child, parent) = (&field.bounds[level - 1], &field.bounds[level]);
        for z in 0..ps {
            for x in 0..ps {
                let hi = child[(2 * z) * cs + (2 * x)]
                    .max(child[(2 * z) * cs + (2 * x + 1)])
                    .max(child[(2 * z + 1) * cs + (2 * x)])
                    .max(child[(2 * z + 1) * cs + (2 * x + 1)]);
                assert_eq!(parent[z * ps + x], hi);
            }
        }
    }
    assert!(field.bounds[0][tree_idx] > field.bounds[0][tree_idx + 1]);

    let mut sampler = Field::sampler();
    let expired = sampler.recenter_until(origin, || true, |_, _| panic!("expired must not run"));
    assert!(expired.is_none());
}
