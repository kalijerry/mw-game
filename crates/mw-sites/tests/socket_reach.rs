//! 真实 `Pass::ALL` 栅格化三维体素可达性与 `UNBREAKABLE` 可达性断言测试。

use mw_sites::{
    assemble_dungeon, compile_site_pieces, layout_pieces, BlockPalette, DungeonSize, FixtureKind,
    Piece, PlannedSite, Rank, SignalPalette, SiteMetrics, Tier,
};
use mw_world::{BlockId, BlockRegistry, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::Palette;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn make_palette(with_mock_signals: bool) -> BlockPalette {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let mut bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    if with_mock_signals {
        bp = bp.with_signals(SignalPalette {
            lever: Some(BlockId(60_001)),
            button: Some(BlockId(60_002)),
            pressure_plate: Some(BlockId(60_003)),
            signal_wire: Some(BlockId(60_004)),
            signal_latch: Some(BlockId(60_005)),
            signal_lamp: Some(BlockId(60_006)),
        });
    }
    bp
}

fn synthetic_site(id: u64, anchor: [i64; 3], bounds: [[i16; 3]; 2]) -> PlannedSite {
    PlannedSite {
        id,
        tier: Tier::Dungeon,
        cell: [0, 0],
        archetype: 0,
        rank: Rank(Tier::Dungeon as u8, Reverse(id), 0, 0),
        anchor,
        bounds: [
            [
                anchor[0] + i64::from(bounds[0][0]),
                anchor[1] + i64::from(bounds[0][1]),
                anchor[2] + i64::from(bounds[0][2]),
            ],
            [
                anchor[0] + i64::from(bounds[1][0]),
                anchor[1] + i64::from(bounds[1][1]),
                anchor[2] + i64::from(bounds[1][2]),
            ],
        ],
        padded_xz: [
            anchor[0] - 80,
            anchor[2] - 80,
            anchor[0] + 80,
            anchor[2] + 80,
        ],
        metrics: SiteMetrics {
            min_h: 60,
            max_h: 64,
            mean_h: 62,
            relief: 4,
            max_step: 2,
            water_permille: 0,
            dominant_biome: Biome::Meadow,
            snow_risk: false,
            shoreline_dir: None,
        },
    }
}

fn rasterize(
    site: &PlannedSite,
    pieces: &[Piece],
    bp: &BlockPalette,
) -> BTreeMap<[i64; 3], BlockId> {
    let compiled = compile_site_pieces(site, pieces, bp);
    let mut world = BTreeMap::new();
    // 严格按桶内已排好的 Pass::ALL 顺序覆写三维体素表。
    for ops in compiled.buckets.values() {
        for op in ops {
            world.insert(op.world, op.block);
        }
    }
    world
}

fn is_open(world: &BTreeMap<[i64; 3], BlockId>, p: [i64; 3], passable: &BTreeSet<BlockId>) -> bool {
    world.get(&p).is_some_and(|b| passable.contains(b))
}

fn is_solid(
    world: &BTreeMap<[i64; 3], BlockId>,
    p: [i64; 3],
    passable: &BTreeSet<BlockId>,
) -> bool {
    world.get(&p).is_some_and(|b| !passable.contains(b))
}

fn flood_reachable(
    world: &BTreeMap<[i64; 3], BlockId>,
    start: [i64; 3],
    passable: &BTreeSet<BlockId>,
) -> BTreeSet<[i64; 3]> {
    let mut seen = BTreeSet::new();
    let mut q = VecDeque::new();
    if !is_open(world, start, passable) {
        return seen;
    }
    seen.insert(start);
    q.push_back(start);
    let hdirs = [[1i64, 0], [-1, 0], [0, 1], [0, -1]];
    while let Some(cur) = q.pop_front() {
        // 水平移动（含 ±1 格台阶）。
        for [dx, dz] in hdirs {
            for dy in [-1i64, 0, 1] {
                let nx = [cur[0] + dx, cur[1] + dy, cur[2] + dz];
                if !seen.contains(&nx)
                    && is_open(world, nx, passable)
                    && is_open(world, [nx[0], nx[1] + 1, nx[2]], passable)
                {
                    seen.insert(nx);
                    q.push_back(nx);
                }
            }
        }
        // 竖井/垂直隧道攀爬（仅限相邻实体壁面/立柱的空气格）。
        let has_grip = hdirs
            .iter()
            .any(|&[dx, dz]| is_solid(world, [cur[0] + dx, cur[1], cur[2] + dz], passable));
        if has_grip {
            for dy in [-1i64, 1] {
                let nx = [cur[0], cur[1] + dy, cur[2]];
                if !seen.contains(&nx) && is_open(world, nx, passable) {
                    seen.insert(nx);
                    q.push_back(nx);
                }
            }
        }
    }
    seen
}

fn passable_set(bp: &BlockPalette) -> BTreeSet<BlockId> {
    let mut s = BTreeSet::new();
    s.insert(bp.air);
    s.insert(bp.lantern);
    s.insert(bp.torch);
    s.insert(bp.ruin_marker);
    s.insert(bp.huts.door_lower);
    s.insert(bp.huts.hatch);
    if let Some(sig) = bp.signals {
        for id in [
            sig.lever,
            sig.button,
            sig.pressure_plate,
            sig.signal_wire,
            sig.signal_latch,
            sig.signal_lamp,
        ]
        .into_iter()
        .flatten()
        {
            s.insert(id);
        }
    }
    s
}

#[test]
fn rasterized_entrance_to_core_and_unbreakables_are_reachable_both_modes() {
    let cases = [
        (42i64, DungeonSize::Small, 1u8),
        (-17, DungeonSize::Medium, 2),
        (2026, DungeonSize::Large, 3),
        (220, DungeonSize::Large, 3), // 触发确定性降级的种子
    ];
    let bp_none = make_palette(false);
    let bp_mock = make_palette(true);
    let anchor = [0i64, 96, 0];

    for (idx, (seed, size, levels)) in cases.into_iter().enumerate() {
        let layout = assemble_dungeon(seed, idx as u64 + 10, size, levels);
        let pieces = layout_pieces(&layout);
        let site = synthetic_site(idx as u64 + 10, anchor, layout.bounds);
        let ent = layout
            .modules
            .iter()
            .find(|m| m.node_id == layout.graph.entrance())
            .unwrap();
        let core = layout
            .modules
            .iter()
            .find(|m| m.node_id == layout.graph.core())
            .unwrap();
        let start = [
            anchor[0] + i64::from(ent.origin[0]),
            anchor[1] + i64::from(ent.origin[1] + 1),
            anchor[2] + i64::from(ent.origin[2]),
        ];
        let core_walk = [
            anchor[0] + i64::from(core.origin[0] + 2),
            anchor[1] + i64::from(core.origin[1] + 1),
            anchor[2] + i64::from(core.origin[2]),
        ];

        for (label, bp) in [("none", &bp_none), ("mock", &bp_mock)] {
            let world = rasterize(&site, &pieces, bp);
            let passable = passable_set(bp);
            let reach = flood_reachable(&world, start, &passable);
            assert!(
                reach.contains(&core_walk),
                "栅格化主路径不可达 mode={label} seed={seed} size={size:?} levels={levels} degraded={}",
                layout.degraded
            );
            // 断言每个 UNBREAKABLE 固定件至少有一个相邻可达格，不被封死。
            for p in &pieces {
                if let Piece::Fixture {
                    pos,
                    kind: FixtureKind::SealedChest | FixtureKind::SealedArchive,
                    ..
                } = *p
                {
                    let wp = [
                        anchor[0] + i64::from(pos[0]),
                        anchor[1] + i64::from(pos[1]),
                        anchor[2] + i64::from(pos[2]),
                    ];
                    let adj_ok = [
                        [1i64, 0, 0],
                        [-1, 0, 0],
                        [0, 0, 1],
                        [0, 0, -1],
                        [0, 1, 0],
                        [0, -1, 0],
                    ]
                    .iter()
                    .any(|&[dx, dy, dz]| reach.contains(&[wp[0] + dx, wp[1] + dy, wp[2] + dz]));
                    assert!(
                        adj_ok,
                        "不可破坏固定件不可达 mode={label} seed={seed} wp={wp:?}"
                    );
                }
            }
        }
    }
}
