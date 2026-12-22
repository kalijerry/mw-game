//! 芯片厂房分区：一座玻璃幕墙的小厂房，四台切片机、四台光刻机。西边的抽屉柜和水罐经管道供硅棒、蒸馏水，
//! 芯片经管道进东边的抽屉柜，搬运车贴着顶棚来回送货。读档后芯片继续变多才算通过。

use crate::ctx::{advance_ms, goto, put, revive, settle};
use crate::plants::{block, off};
use crate::ZoneReport;
use mw_play::{ChestStack, VoxelGame};
use mw_world::BlockPos;

/// 厂房外壳的西北下角；这一层是地板，与地面齐平。z 避开抽水机分区（z=0）。
pub const ORIGIN: BlockPos = BlockPos::new(470, 64, 100);
/// 外壳最后一格相对 [`ORIGIN`] 的位置。
const LAST: [i32; 3] = [18, 6, 10];
/// 切片机与光刻机各占一排，每排在这几个 x。
const COLUMNS: [i32; 4] = [4, 7, 10, 13];
/// 供硅棒的抽屉柜、供蒸馏水的水罐、收芯片的抽屉柜。
const RODS: [i32; 3] = [-4, 1, 3];
const WATER: [i32; 3] = [-4, 1, 7];
const CHIPS: [i32; 3] = [21, 1, 7];
/// 开工前放进去的硅棒，以及蒸馏水的毫升数。
const STOCK: (u32, u32) = (2_048, 96_000);
const TERMINAL: [i32; 3] = [2, 1, 1];
/// 墙上的口、厂外的管线和电源，以及厂内的终端。
const FITTINGS: [([i32; 3], &str); 19] = [
    (RODS, "drawer_1"),
    ([-3, 1, 3], "pipe_t0"),
    ([-2, 1, 3], "pipe_t0"),
    ([-1, 1, 3], "pipe_t0"),
    ([0, 1, 3], "port_item_in"),
    (WATER, "tank_t2"),
    ([-3, 1, 7], "fluid_pipe_t0"),
    ([-2, 1, 7], "fluid_pipe_t0"),
    ([-1, 1, 7], "fluid_pipe_t0"),
    ([0, 1, 7], "port_fluid_in_t1"),
    ([18, 1, 7], "port_item_out"),
    ([19, 1, 7], "pipe_t0"),
    ([20, 1, 7], "pipe_t0"),
    (CHIPS, "drawer_1"),
    ([18, 1, 3], "port_energy_t5"),
    ([19, 1, 3], "cable_t5"),
    ([20, 1, 3], "cable_t5"),
    ([21, 1, 3], "creative_source"),
    (TERMINAL, "plant_terminal_wafer"),
];

/// 外壳上某一格用什么方块：南面和半个屋顶是玻璃，转角立柱，屋顶上嵌一排过滤单元。
fn shell([x, y, z]: [i32; 3]) -> &'static str {
    let pillar = x % 6 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (6, 3 | 7) if x % 3 == 1 => "plant_filter_t3",
        (6, 4..=6) if !pillar => "plant_glass",
        (6, _) => "plant_roof",
        (_, 0 | 10) if pillar => "plant_column",
        (_, 10) => "plant_glass",
        _ => "plant_wall",
    }
}

fn assemble(game: &mut VoxelGame) -> Result<(), String> {
    for x in 0..=LAST[0] {
        for y in 0..=LAST[1] {
            for z in 0..=LAST[2] {
                let at = [x, y, z];
                if (0..3).any(|i| at[i] == 0 || at[i] == LAST[i]) {
                    let id = block(game, shell(at))?;
                    put(game, off(ORIGIN, at), id)?;
                }
            }
        }
    }
    let rows = [(3, "wafer_saw_t3"), (7, "wafer_stepper_t3")];
    let machines = rows
        .iter()
        .flat_map(|&(z, name)| COLUMNS.map(|x| ([x, 1, z], name)));
    for (at, name) in machines.chain(FITTINGS) {
        let id = block(game, name)?;
        put(game, off(ORIGIN, at), id)?;
    }
    Ok(())
}

fn item(game: &VoxelGame, key: &str) -> Result<mw_items::ItemId, String> {
    game.items().id(key).ok_or(format!("缺少物品 {key}"))
}

/// 装满供料的柜子和水罐。
fn stock(game: &mut VoxelGame) -> Result<(), String> {
    let rods = ChestStack::new(item(game, "rod_silicon")?, STOCK.0);
    let shelf = game.chest_at(off(ORIGIN, RODS)).ok_or("硅棒柜没搭好")?;
    let put = shelf.write().map_err(|_| "硅棒柜被占用")?.give(rods);
    let ind = game.industry().ok_or("工业未装配")?;
    let water = ind.shop.fluid_id("distilled_water").ok_or("缺少蒸馏水")?;
    let tank = game.tank_at(off(ORIGIN, WATER)).ok_or("水罐没搭好")?;
    let mut tank = tank.write().map_err(|_| "水罐被占用")?;
    let filled = tank.fill(water, STOCK.1).map_err(|e| format!("{e:?}"))?;
    match (put, filled) {
        STOCK => Ok(()),
        got => Err(format!("供料没装满：{got:?}")),
    }
}

/// 芯片柜里有多少颗。
fn chips(game: &mut VoxelGame) -> Result<u32, String> {
    let chip = item(game, "chip_g2")?;
    let shelf = game.chest_at(off(ORIGIN, CHIPS)).ok_or("芯片柜不见了")?;
    let shelf = shelf.read().map_err(|_| "芯片柜被占用")?;
    Ok(shelf.count_of(chip.0))
}

/// 搬空芯片柜，返回搬走多少颗。
fn take_all(game: &mut VoxelGame) -> Result<u32, String> {
    let n = chips(game)?;
    let chip = item(game, "chip_g2")?;
    let shelf = game.chest_at(off(ORIGIN, CHIPS)).ok_or("芯片柜不见了")?;
    let mut shelf = shelf.write().map_err(|_| "芯片柜被占用")?;
    Ok(shelf.take(n, &|id| id == chip.0).map_or(0, |s| s.count))
}

/// 搭好厂房，备料，推进到洁净度达标并出芯片。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let center = off(ORIGIN, [9, 1, 5]);
    revive(game);
    goto(game, center)?;
    assemble(game)?;
    settle(game, 5);
    // 管线两头都能进出货，用箭头定下往哪边流。
    for (from, to) in [([-3, 1, 3], [-2, 1, 3]), ([19, 1, 7], [20, 1, 7])] {
        if !game.set_arrow(off(ORIGIN, from), off(ORIGIN, to)) {
            return Err(format!("管道 {from:?} 定不了方向"));
        }
    }
    stock(game)?;
    advance_ms(game, 60_000);
    let line = match chips(game)? {
        0 => {
            let page = game.site_page_at(off(ORIGIN, TERMINAL));
            format!("FAIL 芯片厂房没有产出芯片：{page:?}")
        }
        n => format!("ok 芯片厂房产出 {n} 颗芯片"),
    };
    Ok(ZoneReport {
        id: "chip-hall".into(),
        center: [center.x, center.y, center.z],
        title: "玻璃幕墙的芯片厂房，搬运车在顶棚下送硅棒和芯片".into(),
        lines: vec![line],
    })
}

/// 读档后接着推进，还要继续出芯片。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    goto(game, off(ORIGIN, [9, 1, 5]))?;
    settle(game, 30);
    // 柜子可能早就满了，先搬空再看还出不出货。
    let kept = take_all(game)?;
    advance_ms(game, 30_000);
    let made = chips(game)?;
    let mark = if kept > 0 && made > 0 { "ok" } else { "FAIL" };
    Ok(vec![format!(
        "{mark} 读档后芯片柜留有 {kept} 颗，搬空后又产出 {made} 颗"
    )])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 搭出来就能成形、达标、出货，路上也真有车。
    #[test]
    fn hall_runs_and_carts_are_on_the_move() {
        let dir = std::env::temp_dir().join(format!("mw-chip-hall-{}", std::process::id()));
        let mut game = crate::campus::open(&dir).unwrap();
        let report = build(&mut game).unwrap();
        assert!(!report.failed(), "{report:?}");
        let mut most = 0;
        for _ in 0..20 {
            advance_ms(&mut game, 500);
            most = most.max(game.carts().len());
        }
        assert!(most > 0, "{report:?}");
        drop(game);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
