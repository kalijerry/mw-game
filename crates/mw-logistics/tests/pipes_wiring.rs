//! 物品管接线集成测试：远坐标分流合流守恒、换算抽屉、长列表分拣器、标签编解码与回滚。

mod fixtures;

use mw_coord::Coord;
use mw_logistics::belt::Segment;
use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::drawer_convert::{fit_large, RATIO};
use mw_logistics::junction::{listed, Junction, NOTHING};
use mw_logistics::labeler::Labeler;
use mw_logistics::pipes::Pipes;
use mw_logistics::route::{Router, ShortestPath};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::tag::{TagMap, TaggedTopology};
use mw_logistics::tag_codec::{decode_tags, encode_tags};
use mw_logistics::{Blocked, Cell, ItemId, Stack};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

const IRON: ItemId = 1;
const COPPER: ItemId = 2;
const BLOCK_IRON: ItemId = 10;
const NUGGET_IRON: ItemId = 11;
const FAR_X: Coord = 1_000_000_000_000;
const FAR_Z: Coord = -900_000_000_000;

fn far_cell(dx: Coord, dy: Coord, dz: Coord) -> Cell {
    [FAR_X + dx, dy, FAR_Z + dz]
}
fn far_pos(dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, dy, FAR_Z + dz)
}

fn stock(slots: usize, limit: u32, item: ItemId, count: u32) -> Chest {
    let mut chest = Chest::new(slots, limit);
    assert_eq!(chest.give(Stack { item, count }), count);
    chest
}

fn total(pipes: &Pipes, docks: &[Cell]) -> u32 {
    let stored: u32 = docks
        .iter()
        .map(|&c| pipes.chest(c).map_or(0, Chest::total))
        .sum();
    stored + pipes.packets().map(|(_, p)| p.stack.count).sum::<u32>()
}

struct WorldGrid(HashMap<BlockPos, BlockId>);

impl BlockAccess for WorldGrid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

fn run_diamond(sliced: bool) -> Pipes {
    let seg = Segment {
        service_ms: 120,
        packet: 4,
    };
    let mut pipes = Pipes::default();
    let (a, b, sink) = (far_cell(0, 10, 0), far_cell(0, 10, 2), far_cell(4, 10, 1));
    for dx in 0..=3 {
        for dz in 0..=2 {
            if !(dx == 2 && dz == 1) {
                assert!(pipes.install(far_cell(dx, 10, dz), seg));
            }
        }
    }
    assert!(pipes.install(sink, seg));
    pipes.attach(a, stock(1, 64, IRON, 24), None).unwrap();
    pipes.attach(b, stock(1, 64, IRON, 24), None).unwrap();
    pipes.attach(sink, Chest::new(1, 64), Some(1)).unwrap();

    let docks = [a, b, sink];
    for round in 0..8 {
        let src = if round % 2 == 0 { a } else { b };
        assert_eq!(pipes.send(src, IRON, 4), Ok(4));
        assert_eq!(total(&pipes, &docks), 48);
        if sliced {
            for _ in 0..10 {
                pipes.advance(17);
                pipes.advance(0);
                assert_eq!(total(&pipes, &docks), 48);
            }
            pipes.advance(10);
        } else {
            pipes.advance(180);
        }
        assert_eq!(total(&pipes, &docks), 48);
    }
    pipes.advance(2_000);
    assert_eq!(pipes.packets().count(), 0);
    assert_eq!(pipes.chest(sink).unwrap().total(), 32);
    assert_eq!(total(&pipes, &docks), 48);
    pipes
}

#[test]
fn far_coord_pipes_split_merge_conservation_and_determinism() {
    assert_eq!(run_diamond(false), run_diamond(true));
}

#[test]
fn pipes_conversion_drawer_large_small_conservation_and_rejection() {
    assert_eq!(fit_large(0, 27, 4), 3);
    assert_eq!(fit_large(10, 27, 5), 1);
    assert_eq!(fit_large(28, 27, 2), 0);
    assert_eq!(fit_large(0, 27, 0), 0);

    let pairs = Arc::new(BTreeMap::from([(BLOCK_IRON, NUGGET_IRON)]));
    let mut drawer = Chest::new(1, 27).with_conversion(Some(pairs));
    let large = Stack {
        item: BLOCK_IRON,
        count: 4,
    };
    assert_eq!(drawer.give(large), 3);
    assert_eq!(drawer.total(), 3 * RATIO);

    let (src, mid, dst) = (far_cell(0, 4, 0), far_cell(1, 4, 0), far_cell(2, 4, 0));
    let mut pipes = Pipes::default();
    for c in [src, mid, dst] {
        assert!(pipes.install(c, Segment::NORMAL));
    }
    pipes.attach(src, drawer, None).unwrap();
    pipes.attach(dst, Chest::new(2, 64), Some(1)).unwrap();

    assert_eq!(pipes.send(src, BLOCK_IRON, 2), Ok(2));
    assert_eq!(pipes.chest(src).unwrap().total(), RATIO);
    pipes.advance(3_000);
    assert_eq!(pipes.chest(dst).unwrap().total(), 2);
    assert_eq!(
        pipes.chest(src).unwrap().total() + pipes.chest(dst).unwrap().total() * RATIO,
        3 * RATIO
    );

    assert_eq!(pipes.send(src, NUGGET_IRON, 4), Ok(4));
    pipes.advance(3_000);
    assert_eq!(pipes.chest(src).unwrap().total(), 5);
    assert_eq!(pipes.chest(dst).unwrap().total(), 6);
    assert_eq!(pipes.packets().count(), 0);
}

#[test]
fn junction_long_sorted_list_nothing_and_set_list_up_to_wiring() {
    let mut j = Junction::new(10);
    let long_list: Vec<ItemId> = (1..=20).map(|i| i * 2).collect();
    assert!(listed(&long_list, 14) && !listed(&long_list, 15));
    assert!(!j.set_list(0, long_list.clone()) && j.set_list_up_to(0, long_list, 20));
    assert!(j.set_list_up_to(1, vec![NOTHING], 1));
    assert!(!j.set_list_up_to(2, vec![IRON, COPPER], 1) && j.set_list(2, vec![COPPER]));

    let open = |_: usize| true;
    assert_eq!(j.choose(14, &open), Ok(0));
    assert_eq!(j.choose(COPPER, &open), Ok(2));
    assert!((3..=9).contains(&j.choose(99, &open).unwrap()));

    let (src, ex_a, ex_b) = (far_cell(0, 0, 0), far_cell(1, 0, 0), far_cell(0, 0, 1));
    let mut pipes = Pipes::default();
    for c in [src, ex_a, ex_b] {
        assert!(pipes.install(c, Segment::NORMAL));
    }
    pipes.attach(src, stock(1, 64, IRON, 8), None).unwrap();
    pipes.attach(ex_a, stock(1, 4, IRON, 4), Some(1)).unwrap();
    pipes.attach(ex_b, Chest::new(1, 8), Some(1)).unwrap();

    let mut router = Junction::new(2);
    assert!(router.set_list(0, vec![IRON]) && router.set_list(1, vec![IRON]));
    let pick = router.choose(IRON, &|i| {
        let cell = if i == 0 { ex_a } else { ex_b };
        pipes.chest(cell).is_some_and(|c| c.space_for(IRON) > 0)
    });
    assert_eq!(pick, Ok(1));
    assert_eq!(pipes.send(src, IRON, 4), Ok(4));
    pipes.advance(2_000);
    assert_eq!(total(&pipes, &[src, ex_a, ex_b]), 12);
    assert_eq!(pipes.chest(ex_b).unwrap().total(), 4);
}

#[test]
fn labeler_tag_codec_and_pipes_cut_rollback_conservation() {
    let reg = fixtures::registry();
    let blocks = ConduitBlocks::from_registry(&reg);
    let origin = far_pos(10, 20, 30);
    let p = |dx: Coord| BlockPos::new(origin.x + dx, origin.y, origin.z);
    let names = [
        "pipe_t0",
        "pipe_t1",
        "fluid_pipe_t0",
        "pipe_t0",
        "pipe_t0",
        "chest",
    ];
    let grid = WorldGrid(
        names
            .iter()
            .enumerate()
            .map(|(i, n)| (p(i as Coord), reg.lookup(&format!("base:{n}")).unwrap()))
            .collect(),
    );
    let labeler = Labeler {
        world: &grid,
        blocks: &blocks,
    };
    let mut tags = TagMap::default();
    assert_eq!(labeler.tag_cell(&mut tags, p(5), 9), 0);
    assert_eq!(labeler.pick(&tags, p(5)), None);
    assert_eq!(
        labeler.tag_line(&mut tags, &[p(0), p(1), p(2), p(3), p(5)], 4),
        3
    );
    assert_eq!(labeler.tag_network(&mut tags, p(3), 7), 1);
    assert_eq!(
        (
            labeler.pick(&tags, p(0)),
            labeler.pick(&tags, p(2)),
            labeler.pick(&tags, p(3))
        ),
        (Some(4), Some(0), Some(7))
    );

    let bytes = encode_tags(&tags);
    let decoded = decode_tags(&bytes).unwrap();
    assert_eq!(decoded, tags);
    assert_eq!(encode_tags(&decoded), bytes);
    let mut bad = bytes;
    bad[0] = 250;
    assert!(decode_tags(&bad).is_err());

    let chest = [reg.lookup("base:chest").unwrap()];
    let route = |from: BlockPos, to: BlockPos| {
        let topo = TaggedTopology {
            world: &grid,
            blocks: &blocks,
            tags: &decoded,
            endpoints: &chest,
            origin: [from.x, from.y, from.z],
        };
        ShortestPath
            .route(&topo, [from.x, from.y, from.z], [to.x, to.y, to.z])
            .is_some()
    };
    assert!(route(p(0), p(1)) && !route(p(1), p(3)));

    let (a, b, c) = (
        [origin.x, origin.y, origin.z],
        [origin.x + 1, origin.y, origin.z],
        [origin.x + 2, origin.y, origin.z],
    );
    let mut pipes = Pipes::default();
    for cell in [a, b, c] {
        assert!(pipes.install(cell, Segment::NORMAL));
    }
    pipes.attach(a, stock(1, 16, IRON, 4), None).unwrap();
    pipes.attach(c, Chest::new(1, 16), Some(1)).unwrap();
    assert_eq!(pipes.send(a, IRON, 4), Ok(4));
    pipes.advance(1_200);
    let sealed = pipes.remove(b).unwrap();
    assert!(sealed.contents().is_some());
    let rejected = pipes.restore(a, sealed).unwrap_err();
    assert!(pipes.restore(b, rejected).is_ok());
    pipes.advance(2_000);
    assert_eq!(
        (pipes.chest(c).unwrap().total(), pipes.packets().count()),
        (4, 0)
    );
}

#[test]
fn pipes_rejection_and_world_edge_coord_safety() {
    let (edge, beside) = ([Coord::MAX, 0, Coord::MIN], [Coord::MAX - 1, 0, Coord::MIN]);
    let mut pipes = Pipes::default();
    assert!(pipes.install(edge, Segment::NORMAL) && !pipes.install(edge, Segment::NORMAL));
    let bad_ms = Segment {
        service_ms: 0,
        packet: 4,
    };
    let bad_pkt = Segment {
        service_ms: 100,
        packet: 0,
    };
    assert!(!pipes.install(beside, bad_ms) && !pipes.install(beside, bad_pkt));
    assert!(pipes.install(beside, Segment::NORMAL));

    pipes.attach(edge, stock(1, 16, IRON, 4), None).unwrap();
    let returned = pipes
        .attach(edge, stock(1, 16, COPPER, 3), Some(1))
        .unwrap_err();
    assert_eq!(returned.total(), 3);
    assert_eq!(pipes.send(edge, COPPER, 1), Err(Blocked::SourceEmpty));
    assert_eq!(pipes.send(edge, IRON, 4), Err(Blocked::NoRoute));
    assert_eq!(pipes.chest(edge).unwrap().total(), 4);
    assert_eq!(pipes.packets().count(), 0);
}
