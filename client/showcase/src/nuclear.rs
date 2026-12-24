//! 核电站样板厂区：约十二万格、能走进去的整座厂区，两座池式大堆芯各带一套整机汽轮机组，
//! 另有八座裂变堆芯和十二台小汽轮机。
//!
//! 造型在 `data/nuclear_plant.txt`，由 `tools/gen_nuclear_plant.py` 生成，不要手改。格式是
//! [`mw_world::boxlist`] 的长方体清单，偏移相对 [`CENTER`]。冷却塔、循环水泵房和开关站已各有独立图纸模块。
//! 大堆芯与大机组见 `nuclear_grand`，燃料厂房见 `nuclear_fuel`，干式贮存场见 `nuclear_store`。
//! 八座小堆芯各用自己多余的热给一台小汽轮机供汽（见 `nuclear_loop`），
//! 另外四台备用，用完灌进去的蒸汽就停。

use crate::nuclear_grand::Grand;
use crate::off;
use mw_world::boxlist::{self, BoxCell};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

mod served;
pub use served::stage;
#[cfg(test)]
mod verify;

const DATA: &str = include_str!("../data/nuclear_plant.txt");
/// 厂区中央的地面格：在出生点正北，南大门朝着出生点。
pub const CENTER: BlockPos = BlockPos {
    x: 0,
    y: 64,
    z: -200,
};

const CORE: &str = "fission_core_controller_t3";
const TURBINE: &str = "turbine_controller_t3";
/// 样板里堆芯与汽轮机的数量，数据改动后对不上就说明造型脚本漏摆了。
#[cfg(test)]
const CORES: usize = 8;
#[cfg(test)]
const TURBINES: usize = 12;
/// 堆芯朝北摆，汽轮机朝南摆，下面的偏移都相对控制器、按摆好的朝向写。
const CORE_POWER: [([i32; 3], &str); 2] = [
    ([-3, 0, 3], "port_energy_t3"),
    ([3, 0, 3], "port_energy_t3"),
];
const TURBINE_POWER: [([i32; 3], &str); 2] = [
    ([-1, 0, -3], "port_energy_t3"),
    ([1, 0, -3], "port_energy_t3"),
];
const STEAM_IN: [i32; 3] = [0, 0, -5];
const STEAM_ML: u32 = 1_500;
/// 一个区块的边长。
const CHUNK: Coord = 16;

/// 按区块归好的方块。
type Chunks = BTreeMap<[Coord; 3], Vec<(BlockPos, &'static str)>>;

/// 数据里的全部方块，和各种控制器的位置。
#[derive(Default)]
struct Plan {
    chunks: Chunks,
    cores: Vec<BlockPos>,
    turbines: Vec<BlockPos>,
    grand: Grand,
}

fn plan() -> Result<Plan, String> {
    let mut plan = Plan::default();
    for BoxCell { key: name, at, .. } in boxlist::parse(DATA)? {
        let at = off(CENTER, at);
        let chunk = [at.x, at.y, at.z].map(|v| v.div_euclid(CHUNK));
        plan.chunks.entry(chunk).or_default().push((at, name));
        match name {
            CORE => plan.cores.push(at),
            TURBINE => plan.turbines.push(at),
            _ => plan.grand.note(name, at),
        }
    }
    Ok(plan)
}
