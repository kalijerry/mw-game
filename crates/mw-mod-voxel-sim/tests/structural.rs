//! 按真实查询次数与格子守恒验收结构支撑，不依赖机器耗时。
use mw_mod_voxel_sim::structural::{Strength, StructuralRules, ACTIVE_LIMIT, CHECKS_PER_STEP};
use mw_mod_voxel_sim::{
    decode_v1, encode_v1, PhysicsRead, PhysicsState, Pos, MAX_CLUSTER_CELLS, MAX_CLUSTER_SPAN,
};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Registry, AIR};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

struct Grid {
    reg: Registry,
    blocks: BTreeMap<Pos, BlockId>,
    wood: BlockId,
    rock: BlockId,
    reads: Cell<usize>,
    missing: Option<Pos>,
}

impl PhysicsRead for Grid {
    fn block(&self, p: Pos) -> Option<BlockId> {
        self.reads.set(self.reads.get() + 1);
        if Some(p) == self.missing {
            return None;
        }
        Some(*self.blocks.get(&p).unwrap_or(&AIR))
    }

    fn registry(&self) -> &dyn BlockRegistry {
        &self.reg
    }
}

impl Grid {
    fn new() -> Self {
        let mut reg = Registry::new();
        let wood = reg.register(BlockDef::solid("base:wood", 0)).unwrap();
        let rock = reg.register(BlockDef::solid("base:stone", 0)).unwrap();
        Self {
            reg,
            wood,
            rock,
            blocks: BTreeMap::new(),
            reads: Cell::new(0),
            missing: None,
        }
    }

    fn state(&self, collapse: bool, topple: bool) -> PhysicsState {
        let mut s = PhysicsState::new();
        s.set_structural_rules(StructuralRules {
            structural_collapse: collapse,
            rigid_toppling: topple,
            materials: [(
                self.wood,
                Strength {
                    bearing: 10,
                    shear: 2,
                },
            )]
            .into(),
        });
        s
    }

    fn fill(&mut self, w: usize, d: usize) {
        for x in 0..w as mw_world::Coord {
            for z in 0..d as mw_world::Coord {
                self.blocks.insert([x, 3, z], self.wood);
            }
        }
    }
}

#[test]
fn no_opt_in_no_reads_and_unchanged_save() {
    let g = Grid::new();
    let mut s = g.state(false, false);
    s.structural_removed([[0, 0, 0]]);
    assert!(s.step_structural(&g, 0).is_empty());
    assert_eq!(g.reads.get(), 0);
    assert_eq!(encode_v1(&s), encode_v1(&PhysicsState::new()));
}

#[test]
fn rechecked_after_committed_removal_and_retry() {
    let mut g = Grid::new();
    let x = 90_000_000_000;
    for y in 1..=5 {
        g.blocks.insert([x, y, 0], g.wood);
    }
    let mut s = g.state(false, true);
    s.notify_changed(&g, [x, 0, 0]);
    let first = s.step_structural(&g, 0);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].cells.len(), 5);
    assert_eq!(first[0].pivot, Some(BlockPos::new(x, 0, 0)));
    assert!(s.step_structural(&g, 0).is_empty());
    s.retry_detachment(&first[0]);
    assert_eq!(s.step_structural(&g, 0), first);
    let mut fall = g.state(true, false);
    fall.notify_changed_many(&g, &[[x, 0, 0], [x, 0, 0]]);
    let event = fall.step_structural(&g, 0);
    assert_eq!(event[0].pivot, None);
    assert_eq!(event[0].cells, first[0].cells);
}

#[test]
fn shear_attenuates_and_both_anchors_share_the_span() {
    let mut g = Grid::new();
    g.fill(6, 1);
    for x in [0, 5] {
        g.blocks.insert([x, 2, 0], g.rock);
    }
    let mut s = g.state(true, false);
    s.structural_removed([[2, 2, 0]]);
    assert!(s.step_structural(&g, 0).is_empty());
    g.blocks.remove(&[5, 2, 0]);
    s.flood_after_blast(&g, &[[5, 2, 0]], 0);
    let event = s.step_structural(&g, 0);
    assert_eq!(event.len(), 1);
    // 左端有直接支撑，剪力余量从 2 到 1，第三格起悬空。
    let free: BTreeSet<_> = event[0].cells.iter().map(|(p, _)| p.x).collect();
    assert_eq!(free, BTreeSet::from([3, 4, 5]));
}

#[test]
fn unloaded_edge_and_active_limit_preserve_the_request() {
    let mut g = Grid::new();
    g.fill(3, 1);
    let mut s = g.state(true, false);
    s.structural_removed([[0, 2, 0]]);
    let before = encode_v1(&s);
    assert!(s.step_structural(&g, ACTIVE_LIMIT).is_empty());
    assert_eq!(encode_v1(&s), before);
    assert_eq!(g.reads.get(), 0);
    g.missing = Some([2, 2, 0]);
    assert!(s.step_structural(&g, 0).is_empty());
    assert!(s.pending_structural() > 0);
    let mut s = decode_v1(&encode_v1(&s)).unwrap();
    g.missing = None;
    let mut adopted = s.clone();
    adopted.adopt_chunks(&g, &[[0, 0, 0]]);
    assert_eq!(adopted.step_structural(&g, 0)[0].cells.len(), 3);
    s.notify_chunk(&g, [0, 0, 0]);
    assert_eq!(s.step_structural(&g, 0)[0].cells.len(), 3);
}

#[test]
fn restored_support_during_scan_invalidates_old_frontier() {
    let mut g = Grid::new();
    g.fill(30, 20);
    let mut s = g.state(true, false);
    s.structural_removed([[0, 2, 0]]);
    assert!(s.step_structural(&g, 0).is_empty());
    g.blocks.insert([0, 2, 0], g.rock);
    s.notify_changed(&g, [0, 2, 0]);
    let events = (0..6)
        .flat_map(|_| {
            s.forget_chunks(&[[8, 0, 8]]);
            s.step_structural(&g, 0)
        })
        .collect::<Vec<_>>();
    assert_eq!(events.len(), 1);
    // 原点与曼哈顿距离 1、2 内的五格仍然附着。
    assert_eq!(events[0].cells.len(), 594);
    assert!(events[0].cells.iter().all(|(p, _)| p.x + p.z > 2));
}

#[test]
fn oversized_platform_is_bounded_every_step_and_resumes_without_loss() {
    for (w, d) in [(80, 64), (230, 1)] {
        let mut g = Grid::new();
        g.fill(w, d);
        let mut s = g.state(true, false);
        s.structural_removed([[0, 2, 0]]);
        let mut delivered = 0;
        for tick in 0..256 {
            if s.pending_structural() == 0 {
                break;
            }
            let bytes = encode_v1(&s);
            if tick == 1 {
                assert!(decode_v1(&bytes[..bytes.len() - 1]).is_err());
            }
            let mut resumed = decode_v1(&bytes).unwrap();
            g.reads.set(0);
            let events = s.step_structural(&g, 0);
            assert!(g.reads.get() <= 6 * CHECKS_PER_STEP);
            assert_eq!(events, resumed.step_structural(&g, 0));
            assert_eq!(encode_v1(&resumed), encode_v1(&s));
            for e in events {
                assert!(e.cells.len() <= MAX_CLUSTER_CELLS);
                let lo = e.cells.iter().map(|(p, _)| p.x).min().unwrap();
                assert!(e.cells.iter().all(|(p, _)| p.x - lo < MAX_CLUSTER_SPAN));
                let mut removed = Vec::new();
                for (p, id) in e.cells {
                    let q = [p.x, p.y, p.z];
                    assert_eq!(g.blocks.remove(&q), Some(id));
                    removed.push(q);
                    delivered += 1;
                }
                s.structural_removed(removed);
            }
        }
        assert_eq!(delivered, w * d);
        assert_eq!(s.pending_structural(), 0);
    }
}

#[test]
fn pending_nodes_survive_slot_exhaustion() {
    let mut g = Grid::new();
    g.fill(9, 1);
    g.blocks.insert([4, 2, 0], g.rock);
    let mut s = g.state(true, false);
    s.structural_removed([[4, 4, 0]]);
    let first = s.step_structural(&g, ACTIVE_LIMIT - 1);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].cells.len(), 2);
    let removed: Vec<_> = first[0]
        .cells
        .iter()
        .map(|(p, _)| [p.x, p.y, p.z])
        .collect();
    for p in &removed {
        g.blocks.remove(p);
    }
    s.structural_removed(removed);
    let rest = s.step_structural(&g, 0);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].cells.len(), 2);
    assert_ne!(first, rest);
}

#[test]
fn all_anchor_patterns_match_independent_span_bound() {
    // 八格长梁 256 种基座组合，单侧剪力余量 2，距任意基座水平不超过两格即稳定。
    let mut g = Grid::new();
    g.fill(8, 1);
    for mask in 0_u16..256 {
        let mut anchors = Vec::new();
        for x in 0..8 {
            let p = [x, 2, 0];
            if mask & (1 << x) != 0 {
                anchors.push(x);
                g.blocks.insert(p, g.rock);
            } else {
                g.blocks.remove(&p);
            }
        }
        let expected: BTreeSet<_> = (0..8)
            .filter(|&x| anchors.iter().all(|&a| (a - x).abs() > 2))
            .collect();
        let mut state = g.state(true, false);
        state.structural_removed([[4, 4, 0]]);
        let events = state.step_structural(&g, 0);
        let mut actual = BTreeSet::new();
        for event in events {
            for (p, _) in event.cells {
                assert!(actual.insert(p.x));
            }
        }
        assert_eq!(actual, expected, "基座组合 {mask:08b}");
    }
}

#[test]
fn weightless_world_keeps_pending_and_falling_blocks_keep_their_owner() {
    let mut g = Grid::new();
    let mut sand = BlockDef::solid("base:sand", 0);
    sand.falling = true;
    let sand = g.reg.register(sand).unwrap();
    g.blocks.insert([0, 4, 0], g.wood);
    g.blocks.insert([1, 4, 0], sand);
    let mut s = PhysicsState::new();
    let m = Strength {
        bearing: 5,
        shear: 2,
    };
    s.set_structural_rules(StructuralRules {
        structural_collapse: true,
        rigid_toppling: false,
        materials: [(g.wood, m), (sand, m)].into(),
    });
    s.set_gravity([0.0; 3]);
    s.structural_removed([[0, 3, 0]]);
    assert!(s.step_structural(&g, 0).is_empty());
    assert_eq!(g.reads.get(), 0);
    s.set_gravity(mw_mod_voxel_sim::DEFAULT_GRAVITY);
    let events = s.step_structural(&g, 0);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].cells, [(BlockPos::new(0, 4, 0), g.wood)]);
}
