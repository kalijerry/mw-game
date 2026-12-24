//! 核电站样板里的大设备：两座池式大堆芯，各推动一套整机汽轮机组，电存进机组旁的储能阵列。
//!
//! 位置都从方块数据里认控制器得来，管道的方向由 `nuclear_loop` 定；装料在布景里，这里记位置和数量。
//! 三分钟的实测：管道跑满后每套机组每秒往阵列里存 13,000 到 14,000 单位，上限是 14,400。

use crate::nuclear::CENTER;
use crate::nuclear_desk;
use crate::nuclear_fuel;
use crate::nuclear_store;
use crate::nuclear_warm;
use crate::off;
use mw_world::BlockPos;

const POOL: &str = "pool_core_controller_t6";
const TURBINE: &str = "grand_turbine_controller_t6";
const TANK: &str = "mass_tank_t3";
const ARRAY: &str = "storage_array_controller";
/// 储能阵列紧挨控制器的能量口，几个口共用一份存量。
pub(crate) const STORE_PORT: [i32; 3] = [0, 0, -1];
/// 新燃料棒的入口，相对控制器，按堆芯朝北写。
pub(crate) const FRESH: [i32; 3] = [-2, 0, 18];
/// 乏燃料棒的退料口，同上。
#[cfg(test)]
pub(crate) const SPENT: [i32; 3] = [2, 0, 18];
/// 一层格架靠外的一格，也相对控制器。
#[cfg(test)]
pub(crate) const GRID: [i32; 3] = [4, -11, 9];
/// 满盘 64 件组件，每件 9 根。
pub(crate) const RODS: u32 = 576;
/// 每个水罐装满。一成蒸汽不回水，满功率时每罐每秒约少 800 毫升，够用五个多小时。
pub(crate) const WATER_ML: u32 = 16_384_000;

/// 大设备的位置。
#[derive(Default)]
pub(crate) struct Grand {
    pub(crate) pools: Vec<BlockPos>,
    pub(crate) turbines: Vec<BlockPos>,
    pub(crate) tanks: Vec<BlockPos>,
    pub(crate) arrays: Vec<BlockPos>,
    pub(crate) basins: Vec<BlockPos>,
    pub(crate) stores: Vec<BlockPos>,
    pub(crate) houses: Vec<BlockPos>,
    pub(crate) desks: Vec<BlockPos>,
    pub(crate) screens: Vec<BlockPos>,
}

/// 大堆芯里的一格：厂区左半边的那座朝南摆，和朝北的相差半圈。
pub(crate) fn cell(pool: BlockPos, [x, y, z]: [i32; 3]) -> BlockPos {
    match pool.x < CENTER.x {
        true => off(pool, [-x, y, -z]),
        false => off(pool, [x, y, z]),
    }
}

impl Grand {
    /// 读数据时记下认得的方块。
    pub(crate) fn note(&mut self, name: &str, at: BlockPos) {
        match name {
            POOL => self.pools.push(at),
            TURBINE => self.turbines.push(at),
            TANK => self.tanks.push(at),
            ARRAY => self.arrays.push(at),
            nuclear_fuel::BASIN => self.basins.push(at),
            nuclear_store::STORE => self.stores.push(at),
            nuclear_warm::HOUSE => self.houses.push(at),
            nuclear_desk::DESK => self.desks.push(at),
            nuclear_desk::SCREEN => self.screens.push(at),
            _ => {}
        }
    }
}
