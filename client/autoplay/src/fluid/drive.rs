//! 蒸汽传动：取水机、小锅炉、蒸汽机摆一行，蒸汽机经变速箱带动流体线上的每台机器。
//!
//! 只管版面里传动和供汽那部分怎么排、锅炉怎么添煤。支线排在主线北面，传动从西头绕过去。

use super::layout::Layout;
use super::{Stage, SHORE_PUMP};
use crate::bot::{Bot, Stuck};
use crate::power::station_tier;
use mw_world::BlockPos;

/// 锅炉烧的燃料和一次塞进去的件数。
pub(super) const FUEL: &str = "coal";
pub(super) const FUEL_LOT: u32 = 16;
/// 锅炉从冷到热要这么多秒。
const WARM_UP: f64 = 100.0;
/// 一台小锅炉供不满机器，做一次比额定慢这么多倍。
const SLOW: f64 = 4.0;

/// 这条线能不能用蒸汽带：最高一档。更高档的蒸汽机是整件大机器，还没接。
pub(super) fn fits(line: &[Stage]) -> bool {
    line.iter().all(|s| station_tier(&s.machine) <= 1)
}

/// 带得动整条线的蒸汽机：蒸汽机只带不高于自己档位的机器。
fn engine(line: &[Stage]) -> &'static str {
    match line.iter().any(|s| station_tier(&s.machine) > 0) {
        true => "steam_engine_t1",
        false => "steam_engine_t0",
    }
}

/// 排出蒸汽线的版面；`shapes` 是每一级机器朝北时占的格子。
///
/// 机器正面朝北排在一行，相邻两台之间留一格管子。背后（南面）先是传动：最深那台机器后面
/// 一排变速箱，浅一些的机器用变速箱接到它背上。再往南一行是蒸汽机、管、锅炉、管、取水机。
pub(super) fn layout(line: &[Stage], shapes: &[Vec<[i32; 3]>]) -> Layout {
    let span = |cells: &[[i32; 3]], axis: usize| {
        let values = cells.iter().map(|c| c[axis]);
        (values.clone().min().unwrap_or(0), values.max().unwrap_or(0))
    };
    let mut plan = Layout {
        pieces: Vec::new(),
        homes: Vec::new(),
        boiler: None,
        bulk: Vec::new(),
        links: Vec::new(),
        covers: Vec::new(),
        taps: Vec::new(),
        arrows: Vec::new(),
        vents: Vec::new(),
        sources: Vec::new(),
        boosted: false,
    };
    let mut west = 0;
    for (i, (stage, cells)) in line.iter().zip(shapes).enumerate() {
        let (min, max) = span(cells, 0);
        // 西头机器的主格在原点。
        let x = if i == 0 { 0 } else { west - min };
        if i > 0 {
            plan.pieces
                .push(("fluid_pipe".to_owned(), [west - 1, 0, 0]));
        }
        plan.pieces.push((stage.machine.clone(), [x, 0, 0]));
        plan.homes.push([x, 0, 0]);
        let others = cells.iter().filter(|&&c| c != [0, 0, 0]);
        plan.bulk.extend(others.map(|c| [x + c[0], c[1], c[2]]));
        west = x + max + 2;
    }
    let back = shapes.iter().map(|c| span(c, 2).1 + 1).max().unwrap_or(1);
    // 取水机不用电，传动只接到要电的机器。
    let powered = |i: &usize| line[*i].machine != SHORE_PUMP;
    let powered: Vec<usize> = (0..line.len()).filter(powered).collect();
    let gear = |x, z| ("gearbox".to_owned(), [x, 0, z]);
    for &i in &powered {
        // 主格正后方第一个空格起，接到传动排。
        let behind = shapes[i].iter().filter(|c| c[0] == 0 && c[1] == 0);
        let first = behind.map(|c| c[2]).max().unwrap_or(0) + 1;
        let x = plan.homes[i][0];
        plan.pieces.extend((first..back).map(|z| gear(x, z)));
    }
    let x_of = |i: Option<&usize>| i.map_or(0, |&i| plan.homes[i][0]);
    let (west, east) = (x_of(powered.first()), x_of(powered.last()));
    plan.pieces.extend((west..=east).map(|x| gear(x, back)));
    let z = back + 1;
    for (dx, key) in [
        (0, engine(line)),
        (-1, "fluid_pipe"),
        (-2, "boiler_small_t0"),
        (-3, "fluid_pipe"),
        (-4, SHORE_PUMP),
    ] {
        plan.pieces.push((key.to_owned(), [west + dx, 0, z]));
    }
    plan.boiler = Some([west - 2, 0, z]);
    plan
}

/// 给蒸汽线加一条支线：支线机器排在主线北面 z=-2（只接单格机器），末级对着第 `join_x` 格。
/// 传动从主线背后那排绕过西头，到支线北面再排一行变速箱。末级接主线的那节管由调用方放。
pub(super) fn branch(plan: &mut Layout, stages: &[Stage], join_x: i32) {
    let xs: Vec<i32> = (0..stages.len() as i32)
        .map(|i| join_x - 2 * (stages.len() as i32 - 1 - i))
        .collect();
    let back = plan.boiler.map_or(2, |b| b[2]) - 1;
    let main = plan.cells().filter(|c| c[2] < back).map(|c| c[0]);
    let west = main.chain(xs.iter().copied()).min().unwrap_or(0) - 1;
    let gear = |x, z| ("gearbox".to_owned(), [x, 0, z]);
    let mut pieces = Vec::new();
    for (i, (stage, &x)) in stages.iter().zip(&xs).enumerate() {
        if i > 0 {
            pieces.push(("fluid_pipe".to_owned(), [x - 1, 0, -2]));
        }
        pieces.push((stage.machine.clone(), [x, 0, -2]));
    }
    let powered = stages.iter().zip(&xs).filter(|s| s.0.machine != SHORE_PUMP);
    let east = powered.map(|s| *s.1).max().unwrap_or(west);
    pieces.extend((west..=east).map(|x| gear(x, -3)));
    pieces.extend((-2..back).map(|z| gear(west, z)));
    let old: Vec<[i32; 3]> = plan.cells().collect();
    pieces.extend(
        (west..=0)
            .map(|x| gear(x, back))
            .filter(|g| !old.contains(&g.1)),
    );
    plan.pieces.extend(pieces);
    // 支线在前：源头先投料。
    plan.homes.splice(0..0, xs.iter().map(|&x| [x, 0, -2]));
}

/// 蒸汽线上等成品的时限：加上升温，再按供汽不足放宽。
pub(super) fn patience(base: f64, machines: usize) -> f64 {
    WARM_UP + base * SLOW * machines as f64
}

impl Bot {
    /// 给锅炉添煤。
    pub(super) fn fire(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.face(at)?;
        // 从窗口放：右键投料要先在背包里分出一叠，刚摆完一串东西时容易和服务端对不上。
        self.insert(at, FUEL, FUEL_LOT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(machine: &str) -> Stage {
        Stage {
            machine: machine.to_owned(),
            product: String::new(),
            items: Vec::new(),
            inputs: Vec::new(),
            ml_in: 0,
            out: 1,
            feed: 1,
            gases: Vec::new(),
            vent: None,
        }
    }

    #[test]
    fn a_side_branch_gets_its_own_gears_without_overlapping_the_main_line() {
        let cell = vec![[0, 0, 0]];
        let main = [stage("a"), stage("b")];
        let mut plan = layout(&main, &[cell.clone(), cell]);
        branch(&mut plan, &[stage(SHORE_PUMP), stage("c")], 2);
        let mut cells: Vec<_> = plan.cells().collect();
        let total = cells.len();
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), total);
        // 支线在前，电解那级的北面要有变速箱。
        assert_eq!(plan.homes[..2], [[0, 0, -2], [2, 0, -2]]);
        assert!(plan.pieces.contains(&("gearbox".to_owned(), [2, 0, -3])));
    }
}
