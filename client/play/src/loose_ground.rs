//! 掉落物脚下的世界与表面材质映射。

use mw_mod_drops::{CellBox, Field, MaterialDef, MaterialId};
use mw_player::{PlayerConfig, Surface};
use mw_world::fluid::drift;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Coord, World};

/// 查询一格阻挡掉落物的局部碰撞盒，单位转为格（`None` 回退整格实心判断）。
pub(crate) fn block_boxes(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    c: [Coord; 3],
) -> Option<Vec<CellBox>> {
    let pos = BlockPos::new(c[0], c[1], c[2]);
    let b = world.block(pos)?;
    if reg.is_liquid(b) || !reg.is_solid(b) {
        return Some(Vec::new());
    }
    let boxes = mw_world::walk::walk_boxes(world, reg, pos)?;
    Some(
        boxes
            .into_iter()
            .map(|aabb| {
                let (min, max) = aabb.to_f32();
                CellBox::new(min, max)
            })
            .collect(),
    )
}

/// 将 `mw-player` 的标准表面类别映射为共享稳定材质标识。
fn surface_material_id(surface: Surface) -> MaterialId {
    let key = match surface {
        Surface::Plain => "base:plain",
        Surface::Ice => "base:ice",
        Surface::Sand => "base:sand",
        Surface::Mud => "base:mud",
        Surface::Snow => "base:snow",
    };
    MaterialId(key.to_owned())
}

/// 按方块名和已冻结物理注册表映射到共享表面材质定义。
pub(crate) fn block_material_in(
    reg: &dyn BlockRegistry,
    block: Option<BlockId>,
    physics: &mw_physics::PhysicsRegistry,
) -> (MaterialId, MaterialDef) {
    let name = block
        .and_then(|id| reg.def(id))
        .map_or("", |d| d.name.as_str());
    let id = if let Some(mat) = physics.block_material(name) {
        mat.clone()
    } else {
        let surface = match name.strip_prefix("base:").unwrap_or(name) {
            "ice" | "pack_ice" | "blue_ice" => Surface::Ice,
            "sand" | "red_sand" | "gravel" => Surface::Sand,
            "clay" | "silt" => Surface::Mud,
            "snow" => Surface::Snow,
            _ => Surface::Plain,
        };
        surface_material_id(surface)
    };
    let def = if id.as_str() == mw_physics::DEFAULT_MATERIAL_ID {
        PlayerConfig::default().surface_material(&id)
    } else {
        physics.material_or_default(&id)
    };
    (id, def)
}

/// 脚下的世界：没加载的区块当作实心，物品不会掉进虚空。
pub(crate) struct Ground<'a> {
    pub(crate) world: &'a World,
    pub(crate) reg: &'a dyn BlockRegistry,
    pub(crate) physics: &'a mw_physics::PhysicsRegistry,
}

impl Ground<'_> {
    fn block(&self, c: [Coord; 3]) -> Option<BlockId> {
        self.world.block(BlockPos::new(c[0], c[1], c[2]))
    }
}

impl Field for Ground<'_> {
    fn solid(&self, c: [Coord; 3]) -> bool {
        self.block(c)
            .is_none_or(|b| self.reg.is_solid(b) && !self.reg.is_liquid(b))
    }

    fn boxes(&self, c: [Coord; 3]) -> Option<Vec<CellBox>> {
        block_boxes(self.world, self.reg, c)
    }

    fn wet(&self, c: [Coord; 3]) -> bool {
        self.block(c).is_some_and(|b| self.reg.is_liquid(b))
    }

    fn flow(&self, c: [Coord; 3]) -> [f32; 2] {
        drift(self.world, self.reg, BlockPos::new(c[0], c[1], c[2]))
    }

    fn material_id(&self, c: [Coord; 3]) -> MaterialId {
        block_material_in(self.reg, self.block(c), self.physics).0
    }

    fn material(&self, c: [Coord; 3]) -> MaterialDef {
        block_material_in(self.reg, self.block(c), self.physics).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_drops::Field;
    use mw_world::{Chunk, ChunkPos, Registry, AIR};

    fn polymerizer_scene(turn: u8) -> (World, Registry, BlockPos, mw_world::BlockId) {
        let mut reg = Registry::new();
        reg.register(mw_world::BlockDef::solid("base:stone", 1))
            .unwrap();
        mw_packs::register_machine_bodies(&mut reg).unwrap();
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
        (world, reg, home, block)
    }

    fn stack_64(_: u32) -> u32 {
        64
    }

    #[test]
    fn polymerizer_platform_catches_drops_allows_pickup_and_lets_items_roll_under() {
        let physics = mw_physics::PhysicsRegistry::with_defaults();
        let (world, reg, home, block) = polymerizer_scene(0);
        let field = Ground {
            world: &world,
            reg: &reg,
            physics: &physics,
        };
        let cells: Vec<BlockPos> = mw_world::body::cells_of(&reg, home, block).collect();
        // 找一格非整格高度、且掉落物足迹范围内上方无更高阻挡的聚合釜平台（高处平台，y >= 4）。
        let (plat_cell, plat_top) = cells
            .iter()
            .copied()
            .filter(|c| c.y >= 4)
            .find_map(|c| {
                let boxes = field.boxes([c.x, c.y, c.z])?;
                let r = mw_mod_drops::RADIUS;
                let lo = 0.5 - r;
                let hi = 0.5 + r;
                let overlapping: Vec<_> = boxes
                    .iter()
                    .filter(|b| b.max[0] > lo && b.min[0] < hi && b.max[2] > lo && b.min[2] < hi)
                    .collect();
                let top = overlapping.iter().map(|b| b.max[1]).fold(0.0f32, f32::max);
                let above_empty = field
                    .boxes([c.x, c.y + 1, c.z])
                    .is_some_and(|b| b.is_empty())
                    || !field.solid([c.x, c.y + 1, c.z]);
                (top > 0.0 && top < 1.0 && above_empty).then_some((c, c.y as f64 + f64::from(top)))
            })
            .expect("聚合釜上应存在非整格高度的可落物平台");

        let mut drops = mw_mod_drops::DropsSystem::empty();
        let drop_pos = [
            plat_cell.x as f64 + 0.5,
            plat_top + 1.5,
            plat_cell.z as f64 + 0.5,
        ];
        drops.spawn(drop_pos, [0.0; 3], 1, 2, 0.0);
        let dt = mw_physics::FIXED_DT as f32;
        for _ in 0..180 {
            drops.step(dt, &field, &stack_64);
        }
        let landed = *drops.iter().next().unwrap();
        let expected_y = plat_top + f64::from(mw_mod_drops::RADIUS);
        assert!(
            (landed.pos[1] - expected_y).abs() < 1e-4,
            "应贴着平台顶面 {expected_y} 停下（而非整格顶 {}），实际 {}",
            plat_cell.y as f64 + 1.0 + f64::from(mw_mod_drops::RADIUS),
            landed.pos[1]
        );
        assert_eq!(landed.vel[1], 0.0);

        // 站在台面上的玩家能直接捡起该掉落物。
        let player = [
            plat_cell.x as f64 + 0.5,
            plat_top + 0.2,
            plat_cell.z as f64 + 0.5,
        ];
        let got = drops.collect_in(
            &mw_mod_drops::DropLocation::overworld(),
            player,
            dt,
            &mut |_, _| 0,
        );
        assert_eq!(got, vec![(1, 2)]);
        assert!(drops.iter().next().is_none());

        // 从釜外向釜底丢入物品（y = 1.28125 底板之上、支腿之间），能滚进机器占地内。
        let min_x = cells.iter().map(|c| c.x).min().unwrap();
        let base_top = field
            .boxes([min_x + 3, 1, 16])
            .and_then(|bs| bs.iter().map(|b| b.max[1]).reduce(f32::max))
            .expect("聚合釜底板应有外形盒");
        let rolled_in = (13..20).any(|z| {
            let Some(entry) = field.boxes([min_x, 1, z]) else {
                return false;
            };
            if entry.iter().any(|b| b.max[1] > base_top + 0.05) {
                return false;
            }
            let mut d = mw_mod_drops::DropsSystem::empty();
            let start_y = f64::from(1.0 + base_top + mw_mod_drops::RADIUS);
            d.spawn(
                [min_x as f64 - 0.5, start_y, z as f64 + 0.5],
                [4.0, 0.0, 0.0],
                1,
                1,
                0.0,
            );
            for _ in 0..120 {
                d.step(dt, &field, &stack_64);
            }
            let final_x = d.iter().next().unwrap().pos[0];
            final_x > min_x as f64 + 0.75
        });
        assert!(rolled_in, "物品应能从釜底空处滚进聚合釜占地范围");
    }

    #[test]
    fn full_stone_ground_matches_solid_only_field() {
        struct StoneOnly {
            mat_id: MaterialId,
            mat: MaterialDef,
        }
        impl Field for StoneOnly {
            fn solid(&self, c: [Coord; 3]) -> bool {
                c[1] <= 0
            }
            fn wet(&self, _: [Coord; 3]) -> bool {
                false
            }
            fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
                [0.0; 2]
            }
            fn material_id(&self, _: [Coord; 3]) -> MaterialId {
                self.mat_id.clone()
            }
            fn material(&self, _: [Coord; 3]) -> MaterialDef {
                self.mat
            }
        }
        let physics = mw_physics::PhysicsRegistry::with_defaults();
        let (world, reg, _, _) = polymerizer_scene(0);
        let (mat_id, mat) = block_material_in(&reg, reg.lookup("base:stone"), &physics);
        let stone_only = StoneOnly { mat_id, mat };
        let field = Ground {
            world: &world,
            reg: &reg,
            physics: &physics,
        };
        let mut a = mw_mod_drops::DropsSystem::empty();
        let mut b = mw_mod_drops::DropsSystem::empty();
        a.spawn([5.5, 4.0, 5.5], [1.5, 0.0, 0.5], 1, 1, 0.0);
        b.spawn([5.5, 4.0, 5.5], [1.5, 0.0, 0.5], 1, 1, 0.0);
        let dt = mw_physics::FIXED_DT as f32;
        for _ in 0..180 {
            a.step(dt, &field, &stack_64);
            b.step(dt, &stone_only, &stack_64);
        }
        let da = *a.iter().next().unwrap();
        let db = *b.iter().next().unwrap();
        assert_eq!(da.pos, db.pos);
        assert_eq!(da.vel, db.vel);
    }
}
