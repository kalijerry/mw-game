use mw_construct::{decode, encode, plan, BuildPlan, JobId, Queue, Site, Supply};
use mw_coord::{coord, Coord};
use mw_structure::{Blueprint, Cell, Facing, Slot, Telescope};
use mw_world::{BlockDef, BlockId, BlockPos, Registry, AIR, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

const DIRT: BlockId = BlockId(1);
const WALL: BlockId = BlockId(2);
const FLORA: BlockId = BlockId(3);
const MACHINE: BlockId = BlockId(4);

#[derive(Default)]
struct TestSite {
    blocks: BTreeMap<BlockPos, BlockId>,
    unloaded: BTreeSet<BlockPos>,
    replaceable: BTreeSet<BlockId>,
    writes: usize,
}

impl Site for TestSite {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        (!self.unloaded.contains(&pos)).then(|| *self.blocks.get(&pos).unwrap_or(&AIR))
    }
    fn replaceable(&self, id: BlockId) -> bool {
        self.replaceable.contains(&id)
    }
    fn place(&mut self, cells: &[(BlockPos, BlockId)]) {
        self.writes += cells.len();
        self.blocks.extend(cells.iter().copied());
    }
}

struct LedgerSupply {
    stock: BTreeMap<BlockId, u32>,
    taken: BTreeMap<BlockId, u32>,
    over_return: u32,
}

impl Supply for LedgerSupply {
    fn take(&mut self, block: BlockId, want: u32) -> u32 {
        let avail = self.stock.entry(block).or_insert(0);
        let got = want.min(*avail);
        *avail -= got;
        *self.taken.entry(block).or_insert(0) += got;
        got.saturating_add(self.over_return)
    }
}

fn supply(items: impl IntoIterator<Item = (BlockId, u32)>) -> LedgerSupply {
    LedgerSupply {
        stock: items.into_iter().collect(),
        taken: BTreeMap::new(),
        over_return: 0,
    }
}

fn site(replaceable: impl IntoIterator<Item = BlockId>) -> TestSite {
    let mut set: BTreeSet<BlockId> = replaceable.into_iter().collect();
    set.insert(AIR);
    TestSite {
        replaceable: set,
        ..TestSite::default()
    }
}

fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos { x, y, z }
}

fn build_registry() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:dirt", 0)).unwrap();
    reg.register(BlockDef::solid("base:wall", 1)).unwrap();
    let mut flora = BlockDef::solid("base:flora", 2);
    flora.solid = false;
    flora.opaque = false;
    reg.register(flora).unwrap();
    let mut machine = BlockDef::solid("base:machine", 3);
    machine.usable = true;
    reg.register(machine).unwrap();
    reg
}

fn run_to_completion(plan: BuildPlan, initial: &[(BlockPos, BlockId)], budget: usize) -> TestSite {
    let mut site = site([DIRT, FLORA]);
    site.blocks.extend(initial.iter().copied());
    let mut queue = Queue::default();
    let job = queue.push(plan).unwrap();
    let mut supply = supply([(WALL, 100), (DIRT, 100)]);
    for _ in 0..200 {
        if queue.status(job).is_none() {
            break;
        }
        queue.advance(job, &mut site, &mut supply, budget);
    }
    assert!(queue.status(job).is_none(), "job should finish");
    assert_eq!(supply.taken.get(&AIR).copied().unwrap_or(0), 0);
    site
}

#[test]
fn plan_orders_layers_and_chunks_with_last_write_wins() {
    let cs = coord(CHUNK_SIZE);
    let cells = [
        (pos(0, 1, 0), DIRT),
        (pos(-1, 0, 0), DIRT),
        (pos(-cs, 0, 0), WALL),
        (pos(0, 0, 0), DIRT),
        (pos(0, 0, 0), WALL),
        (pos(-cs - 1, 0, 0), DIRT),
    ];
    let want = [
        (pos(-cs - 1, 0, 0), DIRT), // chunk x = -2
        (pos(-cs, 0, 0), WALL),     // chunk x = -1
        (pos(-1, 0, 0), DIRT),      // chunk x = -1
        (pos(0, 0, 0), WALL),       // chunk x = 0, last write wins
        (pos(0, 1, 0), DIRT),       // upper layer
    ];
    assert_eq!(BuildPlan::new(cells).cells(), want);
}

#[test]
fn hall_respects_solid_usable_flora_and_equal_blocks() {
    let reg = build_registry();
    let now = |p: BlockPos| match p.x {
        0 => Some(WALL),      // equal to want -> skipped
        1 | 2 => Some(FLORA), // non-solid: replaceable for solid, not dug for AIR
        3 => Some(MACHINE),   // usable -> spared even when natural predicate matches
        4 | 5 => Some(DIRT),  // natural solid: dug for AIR; overridden by device at 5
        _ => None,            // unloaded: keep solid want, drop AIR want
    };
    let wants = [WALL, WALL, AIR, WALL, AIR, AIR, WALL, AIR];
    let hall = wants
        .into_iter()
        .enumerate()
        .map(|(x, id)| (pos(x as Coord, 0, 0), id));
    let device = BuildPlan::new([(pos(5, 0, 0), MACHINE)]);
    let combined = device.with_hall(hall, now, &reg, |n| n == "base:dirt" || n == "base:machine");
    assert_eq!(
        combined.cells(),
        [
            (pos(1, 0, 0), WALL),
            (pos(4, 0, 0), AIR),
            (pos(5, 0, 0), MACHINE),
            (pos(6, 0, 0), WALL),
        ]
    );
}

#[test]
fn plan_clamps_telescope_segments_and_handles_no_controller() {
    let cell = |x, id| Cell {
        at: [x, 0, 0],
        slot: Slot::Shell {
            allowed: vec![id],
            optional: false,
        },
    };
    let bp = Blueprint {
        id: "pipe".into(),
        controllers: Vec::new(),
        cells: vec![cell(0, WALL)],
        telescope: Some(Telescope {
            step: [1, 0, 0],
            cells: vec![cell(1, DIRT)],
            tail: vec![cell(2, WALL)],
            min: 2,
            max: 3,
        }),
    };
    let choose = |s: &Slot| match s {
        Slot::Shell { allowed, .. } => allowed.first().copied(),
        _ => None,
    };
    for (seg, want_len) in [(0, 4), (99, 5)] {
        let p = plan(&bp, pos(10, 5, 10), Facing::North, seg, choose);
        assert_eq!(p.cells().len(), want_len);
    }
    for facing in [Facing::North, Facing::East, Facing::South, Facing::West] {
        assert_eq!(plan(&bp, pos(0, 0, 0), facing, 2, choose).cells().len(), 4);
    }
}

#[test]
fn step_determinism_and_hollow_excavation_cost_no_material() {
    let cells = [
        (pos(0, 0, 0), WALL),
        (pos(1, 0, 0), AIR),
        (pos(2, 0, 0), WALL),
        (pos(3, 0, 0), AIR),
        (pos(0, 1, 0), DIRT),
    ];
    let initial = [(pos(1, 0, 0), DIRT), (pos(3, 0, 0), FLORA)];
    let p = BuildPlan::new(cells);
    let r1 = run_to_completion(p.clone(), &initial, 1);
    let r3 = run_to_completion(p.clone(), &initial, 3);
    let r100 = run_to_completion(p, &initial, 100);
    assert_eq!(r1.blocks, r3.blocks);
    assert_eq!(r1.blocks, r100.blocks);
    assert_eq!((r1.writes, r3.writes, r100.writes), (5, 5, 5));
    assert_eq!(r1.blocks.get(&pos(1, 0, 0)), Some(&AIR));
    assert_eq!(r1.blocks.get(&pos(3, 0, 0)), Some(&AIR));
}

#[test]
fn conservation_and_over_return_clamping_across_batch_lifecycle() {
    let mut site = site([DIRT]);
    let mut queue = Queue::default();
    let job = queue
        .push(BuildPlan::new((0..6).map(|x| (pos(x, 0, 0), WALL))))
        .unwrap();
    let mut supply = supply([(WALL, 10)]);
    supply.over_return = 5;

    let b1 = queue.claim(job, &site, &mut supply, 10, 4).0.unwrap();
    assert_eq!((b1.cells.len(), supply.taken[&WALL]), (4, 4));
    let up: Vec<_> = queue.upcoming(job).collect();
    assert_eq!((up[0], up.len()), (b1.cells[0].0, 6));

    // Before finish: 1 already target (spare), 1 blocked, 1 unloaded, 1 replaceable.
    site.blocks.insert(b1.cells[0].0, WALL);
    site.blocks.insert(b1.cells[1].0, MACHINE);
    site.unloaded.insert(b1.cells[2].0);
    let mut refunded = queue.finish(job, b1.id, &mut site)[&WALL];
    assert_eq!((refunded, site.writes), (3, 1));

    let b2 = queue.claim(job, &site, &mut supply, 10, 2).0.unwrap();
    refunded += queue.release(job, b2.id)[&WALL];
    assert!(queue.claim(job, &site, &mut supply, 10, 2).0.is_some());
    refunded += queue.cancel(job)[&WALL];
    assert_eq!(supply.taken[&WALL], site.writes as u32 + refunded);
    assert_eq!(queue.status(job), None);
}

#[test]
fn paused_finish_drops_job_and_invalid_ids_are_safe_noops() {
    let mut queue = Queue::default();
    assert_eq!(queue.push(BuildPlan::default()), None);
    let ghost = JobId(999);
    let mut site = site([]);
    let mut supply = supply([(WALL, 5)]);
    queue.set_paused(ghost, true);
    assert_eq!(queue.advance(ghost, &mut site, &mut supply, 5).placed, 0);
    assert_eq!(queue.claim(ghost, &site, &mut supply, 5, 5).0, None);
    assert!(queue.finish(ghost, 1, &mut site).is_empty());
    assert!(queue.release(ghost, 1).is_empty());
    assert!(queue.cancel(ghost).is_empty());
    assert!(queue.batches(ghost).is_empty());
    assert_eq!(queue.upcoming(ghost).count(), 0);

    let job = queue.push(BuildPlan::new([(pos(0, 0, 0), WALL)])).unwrap();
    let batch = queue.claim(job, &site, &mut supply, 5, 1).0.unwrap();
    queue.set_paused(job, true);
    assert_eq!(queue.claim(job, &site, &mut supply, 5, 1).0, None);
    assert!(queue.finish(job, 9999, &mut site).is_empty());
    assert!(queue.finish(job, batch.id, &mut site).is_empty());
    assert_eq!((queue.status(job), site.writes), (None, 1));
}

#[test]
fn codec_round_trips_multi_job_far_coords_and_rejects_corrupt_bytes() {
    let reg = build_registry();
    let empty_bytes = encode(&Queue::default(), &reg);
    assert_eq!(decode(&empty_bytes, &reg).unwrap(), Queue::default());

    let far = mw_coord::from_i64(99_900_000_000).unwrap_or(coord(1 << 20));
    let mut q = Queue::default();
    let j1 = q.push(BuildPlan::new([(pos(far, 2, -far), WALL)])).unwrap();
    let j2 = q
        .push(BuildPlan::new([(pos(0, 0, 0), DIRT), (pos(1, 0, 0), WALL)]))
        .unwrap();
    let site = site([]);
    let mut supply = supply([(WALL, 10), (DIRT, 10)]);
    assert!(q.claim(j1, &site, &mut supply, 10, 1).0.is_some());
    q.set_paused(j2, true);

    let bytes = encode(&q, &reg);
    let back = decode(&bytes, &reg).unwrap();
    assert_eq!((&back, encode(&back, &reg)), (&q, bytes.clone()));

    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert!(!decode(&bad_magic, &reg).unwrap_err().to_string().is_empty());
    assert!(decode(&bytes[..bytes.len() - 1], &reg).is_err());
    assert!(decode(&bytes, &Registry::new()).is_err());

    // Corrupt empty-palette queue with 1 job, total = 0, and 1 cell using OOB slot 0.
    let mut bad = empty_bytes;
    bad[20..28].copy_from_slice(&1u64.to_le_bytes());
    for v in [1u64, 0, 0, 1] {
        bad.extend_from_slice(&v.to_le_bytes());
    }
    bad.extend_from_slice(&[0u8; 24]);
    bad.extend_from_slice(&0u16.to_le_bytes());
    assert!(decode(&bad, &reg).is_err());
}
