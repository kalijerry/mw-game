//! 附着空间重力方块集成测试公用夹具：标准测试方块表与大环参考系构造。
#![allow(dead_code)]

use mw_motion::{Act, Drive, Quat, Rig, Seat, Time};
use mw_physics::{frame_sample_from_rig, FrameSample};
use mw_ring::RingShape;
use mw_space::{Grid, Placed};
use mw_space_fall::SpaceEnv;
use mw_space_store::{Space, Wrap};
use mw_world::{coord, Aabb, BlockDef, BlockId, BlockPos, Registry, Shape};
use std::sync::Arc;

/// 常用测试方块编号集合。
pub struct TestBlocks {
    pub reg: Registry,
    pub stone: BlockId,
    pub sand: BlockId,
    pub torch: BlockId,
    pub slab: BlockId,
    pub water: BlockId,
}

impl TestBlocks {
    /// 构造包含石块、沙、火把、半砖与水的只读方块注册表。
    pub fn new() -> Self {
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 0)).unwrap();

        let mut sand_def = BlockDef::solid("base:sand", 1);
        sand_def.falling = true;
        let sand = reg.register(sand_def).unwrap();

        let mut torch_def = BlockDef::solid("base:torch", 2);
        torch_def.solid = false;
        torch_def.shape = Shape::Cross(Aabb::new([12, 0, 12], [20, 20, 20]));
        torch_def.needs_support = true;
        let torch = reg.register(torch_def).unwrap();

        let mut slab_def = BlockDef::solid("base:stone_slab", 3);
        slab_def.shape = Shape::Boxes(Arc::from([Aabb::new([0, 0, 0], [32, 16, 32])]));
        let slab = reg.register(slab_def).unwrap();

        let mut water_def = BlockDef::solid("base:water", 4);
        water_def.solid = false;
        water_def.liquid = true;
        let water = reg.register(water_def).unwrap();

        Self {
            reg,
            stone,
            sand,
            torch,
            slab,
            water,
        }
    }
}

/// 构造铺好三层表皮（`h = -1, -2, -3`）的大环空间。
pub fn paved_ring_space(shape: RingShape, stone: BlockId) -> Space {
    let wrap = Wrap::new(shape.along(), shape.around()).expect("valid ring wrap");
    let mut space = Space::looped(wrap);
    for u in 0..shape.along() as i32 {
        for s in 0..shape.around() as i32 {
            for h in [-1, -2, -3] {
                space.set(BlockPos::new(coord(u), coord(h), coord(s)), stone);
            }
        }
    }
    space.take_changes();
    space
}

/// 按解析 `Drive` 在给定游戏时刻构造大环的 `SpaceEnv`。
pub fn ring_env_at<'a>(
    shape: RingShape,
    drive: Drive,
    now_ms: u64,
    gravity_outer: [f64; 3],
) -> SpaceEnv<'a> {
    let mut rig = Rig::new();
    let seat = Seat {
        at: [0.0; 3],
        turn: Quat::IDENTITY,
    };
    let act = Act::Spin([0.0, 0.0, 1.0]);
    let id = rig.add(None, seat, act, drive).unwrap();
    let now = Time::from_ms(now_ms as i64);
    let pose = rig.pose(id, now).unwrap();
    let sample: FrameSample = frame_sample_from_rig(&rig, id, act, now, gravity_outer).unwrap();
    SpaceEnv::new(
        Placed {
            grid: Grid::Ring(shape),
            pose,
        },
        sample,
    )
}
