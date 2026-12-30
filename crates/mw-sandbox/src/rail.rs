//! 铁轨、加速铁轨、探测铁轨与激活铁轨的方块登记。
//!
//! 形状不存状态：相邻铁轨之间由客户端的连接臂自己接上，矿车走到哪看到哪。
//! 这里的外形是服务端与没有资源包时用的薄板。

use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};

/// 普通铁轨的方块名。
pub const RAIL_BLOCK: &str = "base:rail";
/// 加速铁轨的方块名。
pub const BOOSTER_BLOCK: &str = "base:rail_booster";
/// 探测铁轨的方块名：矿车压过时输出信号，旁边比较器可读取容器矿车满度。
pub const DETECTOR_BLOCK: &str = "base:rail_detector";
/// 激活铁轨的方块名：通电弹下乘客、锁住漏斗矿车、引爆炸药矿车。
pub const ACTIVATOR_BLOCK: &str = "base:rail_activator";

/// 全部底座铁轨方块名（前两项保持既有顺序，新项追加在末尾）。
pub const ALL_RAIL_BLOCKS: [&str; 4] = [RAIL_BLOCK, BOOSTER_BLOCK, DETECTOR_BLOCK, ACTIVATOR_BLOCK];

/// 判断方块名是否属于底座铁轨家族。
pub fn is_rail_block(name: &str) -> bool {
    ALL_RAIL_BLOCKS.contains(&name)
}

/// 登记四种铁轨，返回新增编号。
pub fn register_rail_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let start = reg.len() as u32;
    for name in ALL_RAIL_BLOCKS {
        let textures = reg
            .texture_slots()
            .solid(name, TextureLayout::Cube)?
            .textures;
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.solid = false;
        def.opaque = false;
        def.needs_support = true;
        def.break_ms = 400;
        def.shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 4, 32])]);
        reg.register(def)?;
    }
    Ok((start..reg.len() as u32).map(BlockId).collect())
}
