//! 经本地服务器搭核电站：同一份方块与管道数据，走服务端的布景接口。
//! 装料的位置和数量沿用各分区模块，这里不重复定。

use super::{plan, Plan, CENTER, CORE_POWER, STEAM_IN, STEAM_ML, TURBINE_POWER};
use crate::off;
use crate::{nuclear_fuel, nuclear_grand, nuclear_loop, nuclear_store, nuclear_warm};
use anyhow::{anyhow, ensure, Result};
use mw_network::authority::Scene;
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

/// 结构成形、口开容量要走的拍数。
pub(super) const FORM_BEATS: usize = 4;
/// 开工后走多久再查（15 秒），蒸汽要先走完最长的一条管。
pub(super) const WARM_BEATS: usize = 300;
/// 贮存场里放的凉透燃料棒。
const SPENT_ROD: &str = "fission_rod_cooled";

pub(super) fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

/// 搭好整座厂区、装好料并发电；有堆芯或汽轮机没在发电时报错。
pub fn stage(scene: &mut Scene<'_>) -> Result<()> {
    let plan = plan().map_err(|e| anyhow!(e))?;
    let blocks = lay(scene, &plan)?;
    scene.beats(FORM_BEATS)?;
    pipes(scene, &plan)?;
    grand(scene, &plan)?;
    scene.beats(FORM_BEATS)?;
    for &at in &plan.turbines {
        scene.feed(arr(at), "turbine_rotor_iron", 1)?;
        // 进汽口外面接着管道的由堆芯供汽，备用的那几台灌一些蒸汽。
        let [x, y, z] = STEAM_IN;
        if blocks.get(&off(at, [x, y, z - 1])) != Some(&"fluid_pipe_t3") {
            scene.pour(arr(off(at, STEAM_IN)), "steam", STEAM_ML)?;
        }
    }
    scene.beats(WARM_BEATS)?;
    let factory = scene.factory()?;
    let power = |at: BlockPos, ports: &[([i32; 3], &str)]| -> u64 {
        let shop = &factory.industry.shop.factory;
        let sources = ports
            .iter()
            .filter_map(|(d, _)| shop.power.site_source(off(at, *d)));
        sources.map(|i| shop.plant.grid().fuel(i)).sum()
    };
    let shop = &factory.industry.shop.factory;
    let charged = plan.grand.arrays.iter().filter(|&&a| {
        let port = off(a, nuclear_grand::STORE_PORT);
        let store = shop.power.site_store(port);
        store.is_some_and(|s| shop.plant.grid().stored(s) > 0)
    });
    let charged = charged.count();
    let cores = plan.cores.iter().filter(|&&a| power(a, &CORE_POWER) > 0);
    let turbines = plan.turbines.iter();
    let turbines = turbines.filter(|&&a| power(a, &TURBINE_POWER) > 0);
    let (cores, turbines) = (cores.count(), turbines.count());
    ensure!(
        cores == plan.cores.len()
            && turbines == plan.turbines.len()
            && charged == plan.grand.arrays.len(),
        "没在发电：堆芯 {cores}/{}，汽轮机 {turbines}/{}，收到大机组电的阵列 {charged}/{}",
        plan.cores.len(),
        plan.turbines.len(),
        plan.grand.arrays.len()
    );
    Ok(())
}

/// 把整座厂区的区块载入。
pub(super) fn load(scene: &mut Scene<'_>, plan: &Plan) -> Result<()> {
    let axis = |f: fn(&BlockPos) -> Coord| {
        let all = plan.chunks.values().flatten().map(|(at, _)| f(at));
        (all.clone().min().unwrap_or(0), all.max().unwrap_or(0))
    };
    let (x, y, z) = (axis(|p| p.x), axis(|p| p.y), axis(|p| p.z));
    scene.load([x.0, y.0, z.0], [x.1, y.1, z.1])
}

/// 先整片载入再摆：大厂房里整块是空气的区块不载入，结构检查会认为有缺口。
fn lay<'a>(scene: &mut Scene<'_>, plan: &'a Plan) -> Result<BTreeMap<BlockPos, &'a str>> {
    let blocks: BTreeMap<BlockPos, &str> = plan.chunks.values().flatten().copied().collect();
    load(scene, plan)?;
    for (&at, &name) in &blocks {
        scene.put(arr(at), name)?;
    }
    Ok(blocks)
}

/// 给每条蒸汽管定方向，给小堆芯旁的水罐装水。
fn pipes(scene: &mut Scene<'_>, plan: &Plan) -> Result<()> {
    for (_, from, next) in nuclear_loop::pipes().map_err(|e| anyhow!(e))? {
        scene.arrow(arr(off(CENTER, from)), arr(off(CENTER, next)))?;
    }
    for &core in &plan.cores {
        let tank = off(core, nuclear_loop::TANK);
        scene.pour(arr(tank), "water", nuclear_loop::WATER_ML)?;
    }
    Ok(())
}

/// 大水罐装水、储能阵列收电、大堆芯和后段设施装料、温室播种。
fn grand(scene: &mut Scene<'_>, plan: &Plan) -> Result<()> {
    let grand = &plan.grand;
    for &at in &grand.tanks {
        scene.pour(arr(at), "water", nuclear_grand::WATER_ML)?;
    }
    for &at in &grand.arrays {
        let factory = scene.factory()?;
        let shop = &mut factory.industry.shop.factory;
        ensure!(
            factory.storage.set_charge_from_any(shop, at, true),
            "储能阵列 {at:?} 没有成形"
        );
    }
    for &pool in &grand.pools {
        let port = nuclear_grand::cell(pool, nuclear_grand::FRESH);
        scene.feed(arr(port), "fission_rod_fresh", nuclear_grand::RODS)?;
    }
    for &basin in &grand.basins {
        let rods = nuclear_fuel::STOCK * nuclear_fuel::ASSEMBLY;
        let port = off(basin, nuclear_fuel::HOT);
        scene.feed(arr(port), "fission_rod_spent", rods)?;
    }
    for &store in &grand.stores {
        let rods = nuclear_store::STOCK * nuclear_store::ASSEMBLY;
        scene.feed(arr(off(store, nuclear_store::COOLED)), SPENT_ROD, rods)?;
    }
    for &house in &grand.houses {
        let at = arr(house);
        scene.command(nuclear_warm::TARGET, "supply", at, "400 1000000")?;
        scene.command(nuclear_warm::TARGET, "choose", at, "base:crop_wheat")?;
        for _ in 0..nuclear_warm::PLANTS {
            scene.command(nuclear_warm::TARGET, "plant", at, "")?;
        }
    }
    Ok(())
}
