//! 成组推进分叉管网时跳过休眠的树：结果必须与逐棵推进一致。

use mw_coord::coord;
use mw_logistics::client::Shared;
use mw_logistics::conduit::Family;
use mw_logistics::net_tree::{End, Segment, Start, Tree};
use mw_logistics::pump::{Drive, Pump};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::tree_link::{TreeLink, TreeState};
use mw_logistics::tree_set::TreeSet;
use mw_logistics::Stack;
use mw_power::PowerClient;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

const TREES: usize = 6;
const CHESTS: usize = 7;

fn tree(at: usize) -> Tree {
    let fork = BlockPos::new(1, 0, 0);
    let end = |k| End::Target(BlockPos::new(2, 0, k));
    let ends = [
        (Start::Root, End::Fork(fork)),
        (Start::Fork(fork), end(0)),
        (Start::Fork(fork), end(1)),
    ];
    let segments = ends.iter().enumerate().map(|(i, &(from, to))| {
        let long = 1 + (at + i) % 3;
        Segment {
            from,
            to,
            cells: (0..long)
                .map(|z| BlockPos::new(0, 5, coord(z as i32)))
                .collect(),
            tiers: (0..long).map(|z| ((at + z) % 8) as u8).collect(),
            wide: vec![at % 2 == 0; long],
        }
    });
    Tree {
        family: Family::ItemPipe,
        tag: 0,
        source: BlockPos::new(0, 0, 0),
        cells: Vec::new(),
        forks: vec![(fork, 0, false)],
        segments: segments.collect(),
    }
}

/// 箱子首尾相接：前一棵树的去处是后一棵或前一棵的来源。
fn links(chests: &[Shared<Chest>]) -> Vec<TreeLink> {
    let link = |i: usize| {
        let to = [(i + 1) % CHESTS, (i * 3 + 2) % CHESTS];
        let targets = to.map(|k| chests[k].clone() as _).to_vec();
        TreeLink::new(&tree(i), chests[i].clone(), targets).unwrap()
    };
    (0..TREES).map(link).collect()
}

fn chests() -> Vec<Shared<Chest>> {
    let make = |_| Arc::new(RwLock::new(Chest::new(2, 16)));
    (0..CHESTS).map(make).collect()
}

/// 对照：每次都逐棵走一遍。
struct Plain(Vec<TreeLink>);

impl Plain {
    fn next(&self, now: u64) -> Option<u64> {
        self.0.iter().filter_map(|l| l.next_event_ms(now)).min()
    }
}

#[test]
fn passing_over_still_runs_matches_visiting_each() {
    let mut rng = 1u64;
    let mut roll = |n: u64| {
        rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (rng >> 33) % n
    };
    let (mut moved, mut idle) = (0, 0);
    for seed in 0..60 {
        let sides = [chests(), chests()];
        let mut set = TreeSet::default();
        set.replace(links(&sides[0]));
        let mut plain = Plain(links(&sides[1]));
        let mut now = 0;
        for step in 0..400 {
            let (op, at, n) = (roll(30), roll(42) as usize, 1 + roll(9) as u32);
            now += [0, 0, 1, 7, 50, 50, 50, 900][roll(8) as usize];
            let tree = at % TREES;
            for (k, chests) in sides.iter().enumerate() {
                let mut chest = chests[at % CHESTS].write().unwrap();
                match op {
                    0 | 1 => assert!(
                        chest.give(Stack {
                            item: n % 3,
                            count: n
                        }) <= n
                    ),
                    2..=4 => drop(chest.take_any(n * 3)),
                    5 => *chest = Chest::new(2, 16),
                    _ => {}
                }
                drop(chest);
                let links = if k == 0 && (6..=9).contains(&op) {
                    set.items_mut()
                } else {
                    &mut plain.0
                };
                match op {
                    6 => drop(links[tree].set_limit(at % 3, (n > 4).then_some(n))),
                    7 => links[tree].set_root_filter(vec![n % 3; at / TREES % 2]),
                    8 => {
                        let turns = n;
                        let pump = Pump::started(Drive::Clockwork { turns }, now);
                        links[tree].set_pump((at < TREES * 2).then_some(pump), None);
                    }
                    9 => {
                        let state = links[tree].capture();
                        links[tree].restore(state).unwrap();
                    }
                    10 if k == 0 => {
                        let old = set.replace(Vec::new());
                        set.replace(old);
                    }
                    _ => {}
                }
            }
            let what = format!("seed {seed}, step {step}, op {op}");
            assert_eq!(set.next_event_ms(now), plain.next(now), "{what}");
            set.deliver(now);
            plain.0.iter_mut().for_each(|l| l.deliver(now));
            set.step(now, &[]);
            plain.0.iter_mut().for_each(|l| l.step(now, &[]));
            assert_eq!(set.next_event_ms(now), plain.next(now), "{what}");
            for (a, b) in sides[0].iter().zip(&sides[1]) {
                assert_eq!(*a.read().unwrap(), *b.read().unwrap(), "{what}");
            }
            let states: Vec<TreeState> = (0..TREES).map(|i| set.capture(i)).collect();
            let want: Vec<TreeState> = plain.0.iter().map(TreeLink::capture).collect();
            assert_eq!(states, want, "{what}");
            let cargo: u32 = want
                .iter()
                .flat_map(|t| &t.lines)
                .map(|l| l.slots.len() as u32)
                .sum();
            moved += u32::from(cargo > 0);
            idle += u32::from(set.next_event_ms(now).is_none());
        }
    }
    assert!(moved > 5_000 && idle > 500, "{moved} {idle}");
}
