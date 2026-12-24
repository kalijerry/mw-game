//! 样板核电站读档后的核对：发电、厂房、运转外观、燃料运送、温室和主控室。

use super::served::{arr, load, stage, FORM_BEATS, WARM_BEATS};
use super::{plan, Plan, CORES, CORE_POWER, STEAM_IN, STEAM_ML, TURBINES, TURBINE_POWER};
use crate::{nuclear_fuel, nuclear_grand, nuclear_loop, nuclear_store, off};
use anyhow::{anyhow, ensure, Context, Result};
use mw_network::authority::{FactoryState, Scene};
use mw_world::BlockPos;

/// 料口里的一件走完四十几格物料管（15 秒），留了余量。
const FUEL_BEATS: usize = 300;
/// 一件从水池走到干式贮存场（30 秒），留了余量。
const STORE_BEATS: usize = 600;

/// 一座设备各能量口发电缓冲的合计（毫单位）。
fn buffered(factory: &FactoryState, at: BlockPos, ports: &[([i32; 3], &str)]) -> u64 {
    let shop = &factory.industry.shop.factory;
    let sources = ports
        .iter()
        .filter_map(|(d, _)| shop.power.site_source(off(at, *d)));
    sources.map(|i| shop.plant.grid().fuel(i)).sum()
}

/// 每座设备的读数：先堆芯后汽轮机。
fn readings(scene: &mut Scene<'_>, plan: &Plan) -> Result<Vec<u64>> {
    let factory = scene.factory()?;
    let cores = plan
        .cores
        .iter()
        .map(|&a| buffered(factory, a, &CORE_POWER));
    let turbines = plan
        .turbines
        .iter()
        .map(|&a| buffered(factory, a, &TURBINE_POWER));
    Ok(cores.chain(turbines).collect())
}

/// 放空汽轮机的缓冲：缓冲满了不再增加，放空后才看得出还在不在发。备用的那几台再灌一次蒸汽。
fn restart_turbines(scene: &mut Scene<'_>, plan: &Plan) -> Result<()> {
    for &at in &plan.turbines {
        let shop = &mut scene.factory()?.industry.shop.factory;
        for (d, _) in TURBINE_POWER {
            if let Some(i) = shop.power.site_source(off(at, d)) {
                shop.plant.grid_mut().take_fuel(i);
            }
        }
        let [x, y, z] = STEAM_IN;
        let outside = scene.block(arr(off(at, [x, y, z - 1])))?;
        if !outside.is_some_and(|n| n.contains("fluid_pipe")) {
            scene.pour(arr(off(at, STEAM_IN)), "steam", STEAM_ML)?;
        }
    }
    Ok(())
}

fn lit(scene: &mut Scene<'_>, at: BlockPos) -> Result<bool> {
    let name = scene.block(arr(at))?;
    Ok(name.is_some_and(|n| n.ends_with("_lit")))
}

fn item(scene: &mut Scene<'_>, key: &str) -> Result<u32> {
    let id = scene.factory()?.industry.shop.items().id(key);
    id.map(|i| i.0).with_context(|| format!("没有物品 {key}"))
}

/// 往 `at` 处口机器的出料格放一件组件。
fn put_out(scene: &mut Scene<'_>, at: BlockPos, rod: u32, n: u32) -> Result<()> {
    let industry = &mut scene.factory()?.industry;
    let put = industry.with_machine(at, |machine| machine.output.insert(rod, n));
    ensure!(put == Some(n), "{at:?} 出料格只收下 {put:?}");
    Ok(())
}

/// `at` 处机器的出料格和收料格里还有几根。
fn held(scene: &mut Scene<'_>, at: BlockPos, rod: u32) -> Result<(u32, u32)> {
    let industry = &mut scene.factory()?.industry;
    let held = industry.with_machine(at, |machine| {
        (machine.output.count(rod), machine.input.count(rod))
    });
    held.with_context(|| format!("{at:?} 不是机器"))
}

/// 堆芯和机组在运转，电存着，两座大楼合格，屏墙和控制台看得到它们。
fn running(scene: &mut Scene<'_>, plan: &Plan) -> Result<()> {
    let grand = &plan.grand;
    for &pool in &grand.pools {
        let shelter = scene.factory()?.powerplants.shelter(pool);
        ensure!(shelter == Some(true), "大堆芯 {pool:?} 不在合格厂房里");
        let grid = nuclear_grand::cell(pool, nuclear_grand::GRID);
        ensure!(
            lit(scene, pool)? && lit(scene, grid)?,
            "大堆芯 {pool:?} 没在运转"
        );
    }
    for &core in &plan.cores {
        ensure!(lit(scene, core)?, "堆芯 {core:?} 没亮起运转外观");
    }
    for &array in &grand.arrays {
        let shop = &scene.factory()?.industry.shop.factory;
        let store = shop.power.site_store(off(array, nuclear_grand::STORE_PORT));
        let stored = store.map(|s| shop.plant.grid().stored(s));
        ensure!(stored > Some(0), "储能阵列 {array:?} 里没有电");
    }
    let desk = *grand.desks.first().context("数据里没有控制台")?;
    let view = scene.factory()?.powerplants.station(desk, |_| true);
    let big = view.reactors.iter().filter(|r| !r.small).count();
    ensure!(big == grand.pools.len(), "控制台上能停下的大堆芯 {big}");
    let mut moving = 0;
    for &screen in &grand.screens {
        let name = scene.block(arr(screen))?.unwrap_or_default();
        ensure!(
            name.ends_with("_lit") || name.ends_with("_ready"),
            "屏暗着：{name}"
        );
        moving += usize::from(name.ends_with("_lit"));
    }
    ensure!(moving > 0, "屏墙上没有在运转的设备");
    for &house in &grand.houses {
        let sites = scene.factory()?.sites.as_ref().context("没有装配站点")?;
        let page = mw_packs::describe_site(sites.sim(), arr(house)).context("温室没有页面")?;
        let warm = page.rows.iter().find(|(k, _)| k == "farm_warm");
        let ml = match warm.map(|(_, v)| v) {
            Some(mw_packs::SiteValue::Text(v)) => v.parse().unwrap_or(0),
            _ => 0u32,
        };
        ensure!(ml > 0, "温室 {house:?} 没收到温水");
    }
    Ok(())
}

/// 两个退料口各送一件进乏燃料水池，再从水池出料口送一件到干式贮存场。
fn fuel_route(scene: &mut Scene<'_>, plan: &Plan) -> Result<()> {
    let grand = &plan.grand;
    let basin = *grand.basins.first().context("数据里没有乏燃料水池")?;
    let store = *grand.stores.first().context("数据里没有干式贮存场")?;
    let spent = item(scene, "fission_rod_spent")?;
    let tank = arr(off(basin, nuclear_fuel::TANK));
    let water = scene.tank(tank, "water")?;
    let outlets: Vec<BlockPos> = grand
        .pools
        .iter()
        .map(|&p| nuclear_grand::cell(p, nuclear_grand::SPENT))
        .collect();
    for &outlet in &outlets {
        put_out(scene, outlet, spent, nuclear_fuel::ASSEMBLY)?;
    }
    scene.beats(FUEL_BEATS)?;
    for &outlet in &outlets {
        let left = held(scene, outlet, spent)?.0;
        ensure!(left == 0, "退料口 {outlet:?} 还剩 {left} 根");
    }
    let waiting = held(scene, off(basin, nuclear_fuel::HOT), spent)?.1;
    ensure!(waiting == 0, "水池料口还剩 {waiting} 根");
    ensure!(scene.tank(tank, "water")? < water, "乏燃料水池没在耗水");
    ensure!(lit(scene, basin)?, "乏燃料水池没亮");

    let cooled = item(scene, "fission_rod_cooled")?;
    let outlet = off(basin, nuclear_fuel::COOLED);
    put_out(scene, outlet, cooled, nuclear_store::ASSEMBLY)?;
    scene.beats(STORE_BEATS)?;
    ensure!(held(scene, outlet, cooled)?.0 == 0, "冷却燃料棒没送走");
    let cask = off(store, nuclear_store::COOLED);
    ensure!(held(scene, cask, cooled)?.1 == 0, "贮存场料口没收空");
    ensure!(lit(scene, store)?, "干式贮存场没亮");
    for d in nuclear_store::BATTERIES {
        let shop = &scene.factory()?.industry.shop.factory;
        let stored = shop.storage_view(off(store, d)).map(|v| v.stored);
        ensure!(stored > Some(0), "贮存场的电池没充上电");
    }
    Ok(())
}

/// 读档后堆芯和汽轮机接着发电，其余设施照常。
fn verify(scene: &mut Scene<'_>) -> Result<()> {
    let plan = plan().map_err(|e| anyhow!(e))?;
    load(scene, &plan)?;
    scene.beats(FORM_BEATS)?;
    let before = readings(scene, &plan)?;
    restart_turbines(scene, &plan)?;
    scene.beats(WARM_BEATS)?;
    let after = readings(scene, &plan)?;
    // 堆芯的缓冲可能早已充满，满了不再增加，只要存下的电没丢。
    for i in 0..after.len() {
        let kept = match i < plan.cores.len() {
            true => after[i] > 0 && after[i] >= before[i],
            false => after[i] > 0,
        };
        ensure!(
            kept,
            "读档后第 {i} 台没接着发电：{} → {}",
            before[i],
            after[i]
        );
    }
    running(scene, &plan)?;
    fuel_route(scene, &plan)
}

#[test]
fn nuclear_zone_generates_power_and_keeps_running_after_reopen() {
    let plan = plan().unwrap();
    assert_eq!((plan.cores.len(), plan.turbines.len()), (CORES, TURBINES));
    let grand = &plan.grand;
    let counts = [
        grand.pools.len(),
        grand.turbines.len(),
        grand.tanks.len(),
        grand.arrays.len(),
        grand.basins.len(),
        grand.stores.len(),
        grand.houses.len(),
    ];
    assert_eq!(counts, [2, 2, 10, 2, 1, 1, 4]);
    assert_eq!(nuclear_loop::fed("steam").unwrap(), CORES);
    assert_eq!(nuclear_loop::fed("main").unwrap(), 8);
    assert_eq!(nuclear_loop::fed("spent").unwrap(), 2);
    for id in ["cooling_tower", "pump_house", "switchyard"] {
        let print = mw_play::HALL_PRINTS.iter().find(|p| p.id == id);
        let print = print.expect("核电站辅助图纸没登记");
        assert_eq!(print.terminal_block, "plant_terminal_reactor");
        assert!(!print.layout().is_empty());
    }

    let dir = std::env::temp_dir().join(format!("mw-nuclear-zone-{}", std::process::id()));
    let made = crate::world::create(&dir, mw_worldgen::FLAT_PRESET, stage);
    let again = made.and_then(|()| crate::world::finish(crate::world::open(&dir)?, &dir, verify));
    std::fs::remove_dir_all(&dir).unwrap();
    again.unwrap();
}
