//! Integration tests for `mw-mod-gridline` lifecycle, wiring, save/load, and determinism.

use mw_gridline::{commission_ms, Cell, Fault, MAX_TOWERS, SITE};
use mw_mod_gridline::{GridlineSite, BLOCKS, MANIFEST};
use mw_runtime::SemVer;
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Coord, Registry, World, WorldEvent, AIR,
};

struct TestBlocks {
    reg: Registry,
    stone: BlockId,
}

impl TestBlocks {
    fn new() -> Self {
        let mut reg = Registry::new();
        for &(name, _) in &BLOCKS {
            let full = format!("base:{name}");
            reg.register(BlockDef::solid(&full, 0))
                .expect("register gridline block");
        }
        let stone = reg
            .register(BlockDef::solid("base:stone", 0))
            .expect("register stone");
        Self { reg, stone }
    }

    fn id(&self, cell: Cell) -> BlockId {
        let &(name, _) = BLOCKS
            .iter()
            .find(|&&(_, c)| c == cell)
            .expect("cell in BLOCKS");
        self.reg
            .lookup(&format!("base:{name}"))
            .expect("registered id")
    }
}

fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn change(p: BlockPos, new: BlockId) -> WorldEvent {
    WorldEvent::BlockChanged {
        pos: p,
        old: AIR,
        new,
    }
}

/// Builds an east-west line with gantry offset 2 and towers at `x0 + 2`, `x0 + 12`, `x0 + 22`.
fn build_line(
    site: &mut GridlineSite,
    world: &World,
    blocks: &TestBlocks,
    x0: Coord,
    y: Coord,
    z: Coord,
) -> (BlockPos, BlockPos, [BlockPos; 3]) {
    let bay0 = pos(x0, y, z);
    let bay1 = pos(x0 + 24, y, z);
    let towers = [pos(x0 + 2, y, z), pos(x0 + 12, y, z), pos(x0 + 22, y, z)];
    let events = vec![
        change(pos(x0 - 2, y, z), blocks.id(Cell::Transformer)),
        change(pos(x0 - 1, y, z), blocks.id(Cell::Switchgear)),
        change(bay0, blocks.id(Cell::Bay)),
        change(towers[0], blocks.id(Cell::Terminal)),
        change(towers[1], blocks.id(Cell::Straight)),
        change(towers[2], blocks.id(Cell::Terminal)),
        change(bay1, blocks.id(Cell::Bay)),
        change(pos(x0 + 25, y, z), blocks.id(Cell::Switchgear)),
        change(pos(x0 + 26, y, z), blocks.id(Cell::Transformer)),
    ];
    site.apply(world, &events);
    (bay0, bay1, towers)
}

#[test]
fn manifest_and_block_table_are_stable() {
    assert_eq!(MANIFEST.id, "gridline");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty());
    assert!(MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["gridline"]);
    assert_eq!(MANIFEST.domains, &["workshop_gridline"]);
    assert_eq!(BLOCKS.len(), 6);
}

#[test]
fn commissioning_lifecycle_and_wires() {
    let blocks = TestBlocks::new();
    let world = World::new();
    let mut site = GridlineSite::new(&blocks.reg);
    let (bay0, bay1, _towers) = build_line(&mut site, &world, &blocks, 0, 0, 0);

    let need = commission_ms(24);
    assert_eq!(need, 12_000);
    assert!(site.pairs().is_empty());
    assert_eq!(site.all_bays(), vec![bay0, bay1]);
    assert_eq!(site.view(pos(99, 0, 0)), None);

    let v0 = site.view(bay0).expect("bay0 view");
    assert_eq!(v0.fault, None);
    assert_eq!(v0.progress, 0);
    assert!(!v0.live);
    assert!(!v0.ring);
    assert_eq!(v0.length, 24);
    assert_eq!(v0.towers, 3);
    assert_eq!(site.wires().len(), 4);
    assert!(site.wires().iter().all(|w| !w.broken));

    site.advance(need / 2);
    let half = site.view(bay0).expect("half view");
    assert_eq!(half.progress, 500);
    assert!(!half.live);
    assert!(site.pairs().is_empty());

    site.advance(u64::MAX);
    let full = site.view(bay0).expect("full view");
    assert_eq!(full.progress, 1000);
    assert!(full.live);
    assert_eq!(site.pairs(), vec![(bay0, bay1)]);
}

#[test]
fn chunk_unload_keeps_line_while_obstruction_and_break_report_faults() {
    let blocks = TestBlocks::new();
    let mut world = World::new();
    let mut site = GridlineSite::new(&blocks.reg);
    let blocker = pos(0, 0, 1);
    let (bay0, bay1, towers) = build_line(&mut site, &world, &blocks, 0, 0, 0);
    site.advance(commission_ms(24));
    assert_eq!(site.pairs(), vec![(bay0, bay1)]);

    // Unloading a chunk must keep the cached line live.
    site.apply(&world, &[WorldEvent::ChunkUnloaded(bay0.chunk())]);
    assert_eq!(site.pairs(), vec![(bay0, bay1)]);

    // Load the chunk containing bay0 with the line blocks present, then place a blocker.
    world.insert_chunk(blocker.chunk(), mw_world::Chunk::filled(AIR));
    world.set_block(pos(-2, 0, 0), blocks.id(Cell::Transformer));
    world.set_block(pos(-1, 0, 0), blocks.id(Cell::Switchgear));
    world.set_block(bay0, blocks.id(Cell::Bay));
    world.set_block(towers[0], blocks.id(Cell::Terminal));
    world.set_block(towers[1], blocks.id(Cell::Straight));
    world.set_block(blocker, blocks.stone);
    let events = world.drain_events();
    site.apply(&world, &events);
    assert_eq!(
        site.view(bay0).expect("blocked").fault,
        Some(Fault::Blocked)
    );
    assert!(site.pairs().is_empty());

    // Clearing the obstruction restores the route.
    world.set_block(blocker, AIR);
    let events = world.drain_events();
    site.apply(&world, &events);
    assert_eq!(site.view(bay0).expect("cleared").fault, None);

    // Removing the middle tower breaks the line and creates a loose wire stub.
    world.set_block(towers[1], AIR);
    let events = world.drain_events();
    site.apply(&world, &events);
    assert_eq!(
        site.view(bay0).expect("broken").fault,
        Some(Fault::Broken([2, 0, 0]))
    );
    assert!(site.wires().iter().any(|w| w.broken));
}

#[test]
fn save_load_roundtrip_large_coords_and_corrupt_rejection() {
    let blocks = TestBlocks::new();
    let world = World::new();
    let mut site = GridlineSite::new(&blocks.reg);
    let x0: Coord = 1_000_000_000_000;
    let (bay0, bay1, _) = build_line(&mut site, &world, &blocks, x0, 64, -2_000_000_000);
    site.advance(commission_ms(24));
    let saved = site.save();

    let mut restored = GridlineSite::new(&blocks.reg);
    restored.load(&saved).expect("valid load");
    assert_eq!(restored.all_bays(), vec![bay0, bay1]);
    assert_eq!(restored.pairs(), vec![(bay0, bay1)]);
    assert_eq!(restored.wires(), site.wires());
    assert_eq!(restored.view(bay0), site.view(bay0));

    // Corrupt payloads must fail without mutating the restored site.
    let mut bad_version = saved.clone();
    bad_version[0] = 99;
    let mut trailing = saved.clone();
    trailing.push(0);
    let mut too_many_towers = vec![1u8];
    too_many_towers.extend(0u32.to_le_bytes()); // 0 cells
    too_many_towers.extend(1u32.to_le_bytes()); // 1 run
    too_many_towers.extend([0u8; 48]); // 2 BlockPos * 24 bytes
    too_many_towers.extend(((MAX_TOWERS + 2) as u32).to_le_bytes());

    for bad in [
        &[][..],
        &bad_version[..],
        &trailing[..],
        &saved[..saved.len() - 1],
        &too_many_towers[..],
    ] {
        assert!(restored.load(bad).is_err());
        assert_eq!(restored.pairs(), vec![(bay0, bay1)]);
        assert_eq!(restored.all_bays(), vec![bay0, bay1]);
    }
}

#[test]
fn double_circuit_ring_and_step_size_determinism() {
    let blocks = TestBlocks::new();
    let world = World::new();
    let offset: Coord = 6;
    assert!(offset <= SITE);

    let mut single_step = GridlineSite::new(&blocks.reg);
    let (a0, a1, _) = build_line(&mut single_step, &world, &blocks, 0, 0, 0);
    let (b0, b1, _) = build_line(&mut single_step, &world, &blocks, 0, 0, offset);
    single_step.advance(commission_ms(24));

    assert_eq!(single_step.pairs(), vec![(a0, a1), (b0, b1)]);
    assert!(single_step.view(a0).expect("a0").ring);
    assert!(single_step.view(b0).expect("b0").ring);

    let mut multi_step = GridlineSite::new(&blocks.reg);
    build_line(&mut multi_step, &world, &blocks, 0, 0, 0);
    build_line(&mut multi_step, &world, &blocks, 0, 0, offset);
    for _ in 0..12 {
        multi_step.advance(1_000);
    }

    assert_eq!(single_step.save(), multi_step.save());
    assert_eq!(single_step.pairs(), multi_step.pairs());
    assert_eq!(single_step.view(a0), multi_step.view(a0));
    assert_eq!(single_step.view(b0), multi_step.view(b0));
}
