//! 联机 `ServerDropField` 与 `SpaceCellField` 的方块外形一致性测试：
//! 整机四朝向、平台落点、釜底滚入均须与单机 `mw_world::walk::walk_boxes` 完全一致。

use super::super::block_table::BlockTable;
use super::super::terrain::TerrainSnapshot;
use super::{walk_cell_boxes, ServerDropField};
use mw_coord::Coord;
use mw_mod_drops::{CellBox, Field};
use mw_physics::FIXED_DT;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};
use std::collections::BTreeMap;
use std::sync::Arc;

struct LocalField<'a> {
    world: &'a World,
    reg: &'a dyn BlockRegistry,
}

impl Field for LocalField<'_> {
    fn solid(&self, c: [Coord; 3]) -> bool {
        let pos = BlockPos::new(c[0], c[1], c[2]);
        self.world
            .block(pos)
            .is_none_or(|b| self.reg.is_solid(b) && !self.reg.is_liquid(b))
    }

    fn boxes(&self, c: [Coord; 3]) -> Option<Vec<CellBox>> {
        let pos = BlockPos::new(c[0], c[1], c[2]);
        let b = self.world.block(pos)?;
        if self.reg.is_liquid(b) || !self.reg.is_solid(b) {
            return Some(Vec::new());
        }
        let boxes = mw_world::walk::walk_boxes(self.world, self.reg, pos)?;
        Some(
            boxes
                .into_iter()
                .map(|a| {
                    let (min, max) = a.to_f32();
                    CellBox::new(min, max)
                })
                .collect(),
        )
    }

    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

fn build_pair(
    turn: u8,
) -> (
    World,
    Registry,
    Arc<BlockTable>,
    ServerDropField,
    BlockPos,
    BlockId,
) {
    let mut reg = Registry::new();
    reg.register(mw_world::BlockDef::solid("base:stone", 1))
        .unwrap();
    mw_packs::register_machine_bodies(&mut reg).unwrap();
    let names: Vec<String> = (0..reg.len() as u32)
        .map(|i| reg.def(BlockId(i)).unwrap().name.clone())
        .collect();
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(&names, &items).unwrap());

    let first = reg.lookup("base:refinery_polymerizer_t4").unwrap();
    let block = BlockId(first.0 + u32::from(turn));
    let ground = reg.lookup("base:stone").unwrap();
    let mut world = World::new();
    for x in 0..2 {
        for z in 0..2 {
            world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
        }
    }
    for x in 0..32 {
        for z in 0..32 {
            world.set_block_with(BlockPos::new(x, 0, z), ground, &reg);
        }
    }
    world.drain_events();
    let home = BlockPos::new(16, 1, 16);
    world.set_block_with(home, block, &reg);
    let events = world.drain_events();
    assert!(mw_world::body::mend(&mut world, &reg, &events).is_empty());

    let mut chunks = BTreeMap::new();
    for x in 0..2 {
        for z in 0..2 {
            let cp = ChunkPos::new(x, 0, z);
            chunks.insert(cp, world.chunk(cp).unwrap().clone());
        }
    }
    let field = ServerDropField::with_table(Arc::clone(&table));
    let snap = TerrainSnapshot {
        placements: 0,
        chunks,
        log: Default::default(),
    };
    field.sync(1, &snap);
    (world, reg, table, field, home, block)
}

fn stack_64(_: u32) -> u32 {
    64
}

#[test]
fn server_and_local_match_on_all_four_polymerizer_orientations() {
    for turn in 0..4 {
        let (world, reg, table, server, home, block) = build_pair(turn);
        let local = LocalField {
            world: &world,
            reg: &reg,
        };
        let cells: Vec<BlockPos> = mw_world::body::cells_of(&reg, home, block).collect();
        // 每一格的碰撞盒列表必须与单机逐盒一致。
        for c in &cells {
            let l_boxes = local.boxes([c.x, c.y, c.z]);
            let s_boxes = server.boxes([c.x, c.y, c.z]);
            assert_eq!(s_boxes, l_boxes, "朝向 {turn} 格 {c:?} 盒子不一致");
            // 同步核对附着空间共用的 walk_cell_boxes 入口。
            let b = world.block(*c).unwrap();
            let space_boxes = walk_cell_boxes(&table, &world, b, [c.x, c.y, c.z]);
            assert_eq!(space_boxes, l_boxes, "朝向 {turn} 格 {c:?} 空间盒子不一致");
        }

        // 选一格高处非整格平台，单机与联机各跑 180 步，落点与速度必须完全一致。
        let (plat_cell, plat_top) = cells
            .iter()
            .copied()
            .filter(|c| c.y >= 4)
            .find_map(|c| {
                let boxes = local.boxes([c.x, c.y, c.z])?;
                let r = mw_mod_drops::RADIUS;
                let lo = 0.5 - r;
                let hi = 0.5 + r;
                let top = boxes
                    .iter()
                    .filter(|b| b.max[0] > lo && b.min[0] < hi && b.max[2] > lo && b.min[2] < hi)
                    .map(|b| b.max[1])
                    .fold(0.0f32, f32::max);
                let above_open = local
                    .boxes([c.x, c.y + 1, c.z])
                    .is_none_or(|b| b.is_empty());
                (top > 0.0 && top < 1.0 && above_open).then_some((c, c.y as f64 + f64::from(top)))
            })
            .expect("聚合釜应存在高处平台");

        let start = [
            plat_cell.x as f64 + 0.5,
            plat_top + 1.5,
            plat_cell.z as f64 + 0.5,
        ];
        let mut dl = mw_mod_drops::DropsSystem::empty();
        let mut ds = mw_mod_drops::DropsSystem::empty();
        dl.spawn(start, [0.4, 0.0, -0.3], 1, 1, 0.0);
        ds.spawn(start, [0.4, 0.0, -0.3], 1, 1, 0.0);
        let dt = FIXED_DT as f32;
        for _ in 0..180 {
            dl.step(dt, &local, &stack_64);
            ds.step(dt, &server, &stack_64);
        }
        let pl = *dl.iter().next().unwrap();
        let ps = *ds.iter().next().unwrap();
        assert_eq!(ps.pos, pl.pos, "朝向 {turn} 单机与联机落点不一致");
        assert_eq!(ps.vel, pl.vel, "朝向 {turn} 单机与联机速度不一致");
        assert!(
            (ps.pos[1] - (plat_top + f64::from(mw_mod_drops::RADIUS))).abs() < 1e-4,
            "朝向 {turn} 应贴合平台 {plat_top}，实际 {}",
            ps.pos[1]
        );
    }
}
