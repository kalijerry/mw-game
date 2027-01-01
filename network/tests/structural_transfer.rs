//! 用两条纯物理宿主路径核对爆破提交、支撑复核、移交、存读档与撞击，不改玩法或网络协议。
use mw_fleet::{Catalog, CollapseBody, UniformGravity};
use mw_mod_blast::{commit_removals, Blown, Rules};
use mw_mod_voxel_sim::structural::{Strength, StructuralRules};
use mw_mod_voxel_sim::{decode_v1, encode_v1, PhysicsRead, PhysicsState, Pos};
use mw_physics::GravityField;
use mw_world::{BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Registry, AIR};
use std::collections::BTreeMap;

struct Grid {
    registry: Registry,
    cells: BTreeMap<Pos, BlockId>,
}

impl PhysicsRead for Grid {
    fn block(&self, p: Pos) -> Option<BlockId> {
        Some(*self.cells.get(&p).unwrap_or(&AIR))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        &self.registry
    }
}

impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        PhysicsRead::block(self, [p.x, p.y, p.z])
    }
}

#[test]
fn committed_blast_to_authoritative_impact() {
    let mut registry = Registry::new();
    let wood = registry.register(BlockDef::solid("base:wood", 0)).unwrap();
    let stone = registry.register(BlockDef::solid("base:stone", 0)).unwrap();
    let catalog = Catalog::read(&registry, registry.len(), |_| false);
    let rules = Rules::new(&registry, |_| true);
    let mut grid = Grid {
        registry,
        cells: BTreeMap::new(),
    };
    for x in -8..=8 {
        grid.cells.insert([x, 0, 0], stone);
    }
    grid.cells.insert([0, 1, 0], stone);
    for y in 2..8 {
        grid.cells.insert([0, y, 0], wood);
    }
    let mut local = PhysicsState::new();
    local.set_structural_rules(StructuralRules {
        structural_collapse: true,
        rigid_toppling: true,
        materials: [(
            wood,
            Strength {
                bearing: 10,
                shear: 3,
            },
        )]
        .into(),
    });
    let mut server = local.clone();
    let blown = Blown {
        fired: vec![],
        armed: vec![],
        broken: vec![[0, 1, 0], [1, 2, 0]],
    };
    let (air, _) = rules.wreck(&blown, |p| PhysicsRead::block(&grid, p), |_| None);
    assert_eq!(air, [[0, 1, 0]]);
    assert!(local.step_structural(&grid, 0).is_empty());
    let rejected = commit_removals(
        &air,
        |_| Ok::<_, ()>(false),
        |cells| local.structural_removed(cells.iter().copied()),
    );
    assert_eq!(rejected, Ok(false));
    assert_eq!(local.pending_structural(), 0);
    let committed = commit_removals(
        &air,
        |edits| {
            for &(p, id) in edits {
                assert_eq!(id, AIR);
                grid.cells.remove(&p);
            }
            Ok::<_, ()>(true)
        },
        |cells| local.structural_removed(cells.iter().copied()),
    );
    assert_eq!(committed, Ok(true));
    server.flood_after_blast(&grid, &air, 0);
    let mut server = decode_v1(&encode_v1(&server)).unwrap();
    let events = local.step_structural(&grid, 0);
    assert_eq!(events, server.step_structural(&grid, 0));
    assert_eq!(events.len(), 1);
    let e = &events[0];
    assert_eq!(e.pivot, Some(BlockPos::new(0, 1, 0)));
    let mut a = CollapseBody::new(&e.cells, &catalog, e.pivot).unwrap();
    let mut b = CollapseBody::new(&e.cells, &catalog, e.pivot).unwrap();
    assert_eq!(e.cells.len(), 6);
    for &(p, id) in &e.cells {
        assert_eq!(grid.cells.remove(&[p.x, p.y, p.z]), Some(id));
    }
    let g = UniformGravity::overworld().sample("base:world", [0.0; 3], 0);
    for tick in 1..=720 {
        if tick == 35 {
            b = CollapseBody::decode(&b.encode(), &catalog).unwrap();
        }
        let hit = a.step(&grid, &catalog, g).unwrap();
        assert_eq!(hit, b.step(&grid, &catalog, g).unwrap());
        if let Some(hit) = hit {
            assert!(tick > 35 && hit.impulse > 0.0);
            assert_eq!(hit.landing.unwrap().len(), 6);
            assert_eq!(a.encode(), b.encode());
            assert!(b.step(&grid, &catalog, g).unwrap().is_none());
            return;
        }
    }
    panic!("倾倒未触地");
}

#[test]
fn hollow_and_solid_blast_volumes_only_schedule_surface() {
    let mut air = Vec::new();
    for x in 0..16 {
        for y in 0..16 {
            for z in 0..16 {
                air.push([x, y, z]);
            }
        }
    }
    let mut registry = Registry::new();
    let wood = registry.register(BlockDef::solid("base:wood", 0)).unwrap();
    let grid = Grid {
        registry,
        cells: [([16, 7, 5], wood)].into(),
    };
    for hollow in [false, true] {
        if hollow {
            air.retain(|&p| p != [5, 5, 5]);
        }
        let mut a = PhysicsState::new();
        a.set_structural_rules(StructuralRules {
            structural_collapse: true,
            rigid_toppling: false,
            materials: [(
                wood,
                Strength {
                    bearing: 3,
                    shear: 1,
                },
            )]
            .into(),
        });
        let mut b = a.clone();
        commit_removals(
            &air,
            |_| Ok::<_, ()>(true),
            |p| a.structural_removed(p.iter().copied()),
        )
        .unwrap();
        b.flood_after_blast(&grid, &air, 0);
        let count = 6 * 16 * 16 + usize::from(hollow);
        assert_eq!(a.pending_structural(), count);
        assert_eq!(b.pending_structural(), count);
        let mut hits = 0;
        for _ in 0..8 {
            let events = a.step_structural(&grid, 0);
            assert_eq!(events, b.step_structural(&grid, 0));
            hits += events.len();
        }
        assert_eq!(hits, 1);
    }
}
