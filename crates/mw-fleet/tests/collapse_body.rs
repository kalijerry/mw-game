//! 结构刚体端到端检验，地形仅读取，所有格子交由宿主记账。
use mw_fleet::{
    Catalog, CollapseBody, CollapseImpact, GravitySample, Stop, UniformGravity, LOOSE_CELLS,
};
use mw_physics::GravityField;
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, AIR,
};
use std::cell::Cell;

struct View<F>(F);

impl<F: Fn(BlockPos) -> Option<BlockId>> BlockAccess for View<F> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0(pos)
    }
}

fn materials() -> (Catalog, BlockId, BlockId) {
    let mut r = Registry::new();
    let wood = r.register(BlockDef::solid("base:wood", 0)).unwrap();
    let metal = r.register(BlockDef::solid("base:iron", 0)).unwrap();
    (Catalog::read(&r, r.len(), |_| false), wood, metal)
}

fn gravity() -> GravitySample {
    UniformGravity::overworld().sample("base:world", [0.0; 3], 0)
}

fn collide(body: &mut CollapseBody, world: &impl BlockAccess, catalog: &Catalog) -> CollapseImpact {
    (0..720)
        .find_map(|_| body.step(world, catalog, gravity()).unwrap())
        .expect("六秒内应当触地")
}

#[test]
fn falling_column_uses_frontier_and_transfers_whole_once() {
    let (catalog, wood, _) = materials();
    let reads = Cell::new(0);
    let floor = View(|p: BlockPos| {
        reads.set(reads.get() + 1);
        Some(if p.y == 0 { wood } else { AIR })
    });
    let cells: Vec<_> = (5..9).map(|y| (BlockPos::new(0, y, 0), wood)).collect();
    let mut body = CollapseBody::new(&cells, &catalog, None).unwrap();
    for _ in 0..30 {
        assert!(body.step(&floor, &catalog, gravity()).unwrap().is_none());
    }
    // 0.25 秒落 0.625 格，每步只需查整柱最前面一格。
    assert_eq!(reads.get(), 30);
    assert!((body.centers().next().unwrap().2[1] - 4.875).abs() < 1e-10);
    let hit = collide(&mut body, &floor, &catalog);
    let mass = f64::from(catalog.cell(wood).unwrap().mass) * 4.0;
    assert!((hit.impulse - mass * (2.0_f64 * 20.0 * 4.0).sqrt()).abs() < 1e-9);
    assert_eq!(hit.fracture, None);
    assert_eq!(hit.segments, vec![cells]);
    let target: Vec<_> = (1..5).map(|y| (BlockPos::new(0, y, 0), wood)).collect();
    assert_eq!(hit.landing, Some(target));
    let mut restored = CollapseBody::decode(&body.encode(), &catalog).unwrap();
    assert!(restored.finished());
    assert_eq!(restored.step(&floor, &catalog, gravity()), Ok(None));
}

#[test]
fn middle_contact_breaks_both_connections_and_conserves_all_cells() {
    let (catalog, _, metal) = materials();
    let at = BlockPos::new(0, 0, 0);
    let post = View(|p| Some(if p == at { metal } else { AIR }));
    let cells: Vec<_> = (-1..=1).map(|x| (BlockPos::new(x, 9, 0), metal)).collect();
    let mut body = CollapseBody::new(&cells, &catalog, None).unwrap();
    let hit = collide(&mut body, &post, &catalog);
    assert_eq!(hit.obstacle, at);
    assert_eq!(hit.fracture, Some(cells[1].0));
    assert_eq!(hit.segments.len(), 3);
    let mut all: Vec<_> = hit.segments.into_iter().flatten().collect();
    all.sort_unstable_by_key(|c| c.0);
    assert_eq!(all, cells);
    assert!(hit.landing.is_none());
}

#[test]
fn symmetrical_column_topples_onto_the_floor_at_large_coordinates() {
    let (catalog, wood, _) = materials();
    let x: Coord = 8_000_000_000;
    let base = BlockPos::new(x, 1, 0);
    let floor = View(|p: BlockPos| Some(if p.y < 1 { wood } else { AIR }));
    let cells: Vec<_> = (2..8).map(|y| (BlockPos::new(x, y, 0), wood)).collect();
    let mut body = CollapseBody::new(&cells, &catalog, Some(base)).unwrap();
    for _ in 0..60 {
        assert_eq!(body.step(&floor, &catalog, gravity()), Ok(None));
    }
    let momentum = body.angular_momentum()[2];
    assert!(momentum < 0.0);
    // 长 6、宽 1 的柱绕底角的惯量为 M(6²+1²)/3，动能来自重力势能。
    let mass = f64::from(catalog.cell(wood).unwrap().mass) * 6.0;
    let center_y = body.centers().map(|(_, _, c)| c[1]).sum::<f64>() / 6.0;
    let kinetic = momentum * momentum / (2.0 * mass * 37.0 / 3.0);
    assert!((kinetic - mass * 20.0 * (5.0 - center_y)).abs() < 1e-8);
    let hit = collide(&mut body, &floor, &catalog);
    assert_eq!(hit.obstacle.y, 0);
    assert!(hit.impulse > 0.0);
    let target: Vec<_> = (x..x + 6).map(|u| (BlockPos::new(u, 1, 0), wood)).collect();
    assert_eq!(hit.landing, Some(target));
}

#[test]
fn off_center_topple_stops_at_wall_and_replays_bit_for_bit() {
    let (catalog, wood, _) = materials();
    let wall = View(|p: BlockPos| Some(if p.z == -4 || p.y == 0 { wood } else { AIR }));
    let base = BlockPos::new(0, 1, 0);
    let mut cells: Vec<_> = (2..=10).map(|y| (BlockPos::new(0, y, 0), wood)).collect();
    cells.push((BlockPos::new(0, 10, -1), wood));
    let mut local = CollapseBody::new(&cells, &catalog, Some(base)).unwrap();
    cells.reverse();
    let mut server = CollapseBody::new(&cells, &catalog, Some(base)).unwrap();
    for _ in 0..40 {
        assert_eq!(local.step(&wall, &catalog, gravity()), Ok(None));
        assert_eq!(server.step(&wall, &catalog, gravity()), Ok(None));
    }
    assert!(local.angular_momentum()[0] < 0.0);
    assert_eq!(local.encode(), server.encode());
    let mut resumed = CollapseBody::decode(&server.encode(), &catalog).unwrap();
    let hit = collide(&mut local, &wall, &catalog);
    assert_eq!(hit.obstacle.z, -4);
    assert!(hit.landing.is_none() && hit.impulse > 0.0);
    assert_eq!(hit, collide(&mut resumed, &wall, &catalog));
    assert_eq!(local.encode(), resumed.encode());
}

#[test]
fn invalid_shapes_and_unloaded_reads_are_atomic() {
    let (catalog, wood, _) = materials();
    let p = BlockPos::new(1, 4, 0);
    let cells = [(p, wood)];
    let mut body = CollapseBody::new(&cells, &catalog, None).unwrap();
    let bytes = body.encode();
    let missing = View(|_| None);
    assert!(matches!(
        body.step(&missing, &catalog, gravity()),
        Err(Stop::Unloaded(_))
    ));
    assert_eq!(bytes, body.encode());
    assert!(CollapseBody::decode(&bytes[1..], &catalog).is_err());
    let mut bad = bytes;
    bad.push(0);
    assert!(CollapseBody::decode(&bad, &catalog).is_err());
    assert!(CollapseBody::new(&cells, &catalog, Some(p)).is_err());
    assert!(CollapseBody::new(&[(p, wood); 2], &catalog, None).is_err());
    assert!(CollapseBody::new(&[(p, wood), (p.offset([2, 0, 0]), wood)], &catalog, None).is_err());
    let large = vec![(p, wood); LOOSE_CELLS + 1];
    assert!(matches!(
        CollapseBody::new(&large, &catalog, None),
        Err(Stop::TooMany)
    ));
}

#[test]
fn rotation_reuses_loaded_chunk_but_never_across_steps() {
    struct Empty(Chunk, Cell<usize>);

    impl BlockAccess for Empty {
        fn block(&self, _: BlockPos) -> Option<BlockId> {
            panic!("已取得整块视图");
        }
        fn chunk_ref(&self, p: ChunkPos) -> Option<&Chunk> {
            assert_eq!(p, ChunkPos::new(0, 0, 0));
            self.1.set(self.1.get() + 1);
            Some(&self.0)
        }
    }

    let (catalog, wood, _) = materials();
    let air = Empty(Chunk::filled(AIR), Cell::new(0));
    let cells: Vec<_> = (4..14).map(|y| (BlockPos::new(4, y, 4), wood)).collect();
    let mut body = CollapseBody::new(&cells, &catalog, Some(BlockPos::new(4, 3, 4))).unwrap();
    for _ in 0..30 {
        assert_eq!(body.step(&air, &catalog, gravity()), Ok(None));
    }
    assert_eq!(air.1.get(), 30);

    // 同区块的 100 列共用一次查询。直落只查下缘，前 30 步仍在同一区块内。
    let slab: Vec<_> = (1..=10)
        .flat_map(|x| (1..=10).map(move |z| (BlockPos::new(x, 9, z), wood)))
        .collect();
    let mut falling = CollapseBody::new(&slab, &catalog, None).unwrap();
    for _ in 0..30 {
        assert_eq!(falling.step(&air, &catalog, gravity()), Ok(None));
    }
    assert_eq!(air.1.get(), 60);
}

#[test]
fn non_solid_occupation_blocks_the_entire_landing() {
    let mut r = Registry::new();
    let wood = r.register(BlockDef::solid("base:wood", 0)).unwrap();
    let mut plant = BlockDef::solid("base:plant", 0);
    plant.solid = false;
    let plant = r.register(plant).unwrap();
    let catalog = Catalog::read(&r, r.len(), |_| false);
    let cells: Vec<_> = (3..6).map(|y| (BlockPos::new(0, y, 0), wood)).collect();
    let world = View(|p: BlockPos| {
        Some(match p.y {
            0 => wood,
            2 => plant,
            _ => AIR,
        })
    });
    let mut body = CollapseBody::new(&cells, &catalog, None).unwrap();
    let hit = collide(&mut body, &world, &catalog);
    assert!(hit.landing.is_none());
    assert_eq!(hit.segments, vec![cells]);
    assert_eq!(hit.fracture, None);
}

#[test]
fn occupied_or_unloaded_rotating_shell_cannot_advance() {
    let (catalog, wood, _) = materials();
    let pivot = BlockPos::new(0, 0, 0);
    let cells: Vec<_> = (1..=5).map(|y| (BlockPos::new(0, y, 0), wood)).collect();
    let mut body = CollapseBody::new(&cells, &catalog, Some(pivot)).unwrap();
    let start = body.encode();
    let occupied = View(|p| Some(if p == cells[0].0 { wood } else { AIR }));
    assert_eq!(
        body.step(&occupied, &catalog, gravity()),
        Err(Stop::Crowded)
    );
    assert_eq!(start, body.encode());
    let air = View(|_| Some(AIR));
    assert_eq!(body.step(&air, &catalog, gravity()), Ok(None));
    let saved = body.encode();
    assert!(matches!(
        body.step(&View(|_| None), &catalog, gravity()),
        Err(Stop::Unloaded(_))
    ));
    assert_eq!(saved, body.encode());
}
