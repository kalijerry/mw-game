//! 化工反应炉：三节多方块的版面。
//!
//! 版面（俯视，北在上）：上游单格机器和流体管排在 z=0，管子往东走到炉子北侧的进料口上方，
//! 向南流进去；控制器在 z=2、炉膛向东，催化床在它脚下一格，线圈在头顶。
//! 供电在控制器南面单独接一列；催化剂塞耗材口，成品从东头的出料口取。
//!
//! 眼下只接得了“反应炉是最后一级、没有支线、上游都是单格机器”的线，其余仍按原版面摆。

use super::layout::{Layout, Piece, FREE_SOURCE};
use super::{Plan, Stage};
use crate::bot::Bot;

/// 耗材口和出料口相对控制器的位置。
pub(super) const SUPPLY: [i32; 3] = [-1, 0, 1];
pub(super) const ITEM_OUT: [i32; 3] = [4, 0, 0];
/// 催化剂物品键；一个够五十批。
pub(super) const CATALYST: &str = "catalyst";
/// 控制器离上游那排几格。
const SOUTH: i32 = 2;
/// 线圈从冷到热另外多等的秒数。
pub(super) const WARM_UP: f64 = 120.0;

pub(super) fn is_reactor(machine: &str) -> bool {
    machine.starts_with("chem_controller_t")
}

/// 除控制器以外的结构件，按摆放顺序：先脚下，再中层，最后头顶。
fn parts(controller: &str) -> Vec<Piece> {
    let tier = controller.rsplit('_').next().unwrap_or("t2");
    let mut out: Vec<Piece> = Vec::new();
    let mut put = |item: String, at: [i32; 3]| out.push((item, at));
    put("catalyst_bed".into(), [0, -1, 0]);
    for x in 1..=3 {
        put(format!("shell_{tier}"), [x, -1, 0]);
    }
    // 控制器脚下的催化床不是整方块，点不上：先摆中层外壳，贴着它的侧面摆控制器。
    for x in 1..=3 {
        put(format!("shell_{tier}"), [x, 0, 0]);
    }
    put(controller.into(), [0, 0, 0]);
    put("port_item_out".into(), ITEM_OUT);
    put("port_item_in".into(), [0, 0, -1]);
    put("port_supply".into(), SUPPLY);
    for x in [1, 2] {
        put(format!("port_fluid_in_{tier}"), [x, 0, -1]);
        put(format!("port_fluid_out_{tier}"), [x, 0, 1]);
    }
    put(format!("port_energy_{tier}"), [0, 0, 1]);
    put("reaction_coil_t2".into(), [0, 1, 0]);
    out
}

impl Layout {
    /// 是不是反应炉版面。
    pub(super) fn is_furnace(&self) -> bool {
        self.pieces.iter().any(|p| p.0 == "catalyst_bed")
    }
}

impl Bot {
    /// 这条线能不能按反应炉版面摆。
    pub(super) fn reactor_fits(&self, line: &Plan) -> bool {
        let single = |s: &Stage| !is_reactor(&s.machine) && self.footprint(&s.machine).len() == 1;
        let Some((last, above)) = line.main.split_last() else {
            return false;
        };
        self.free(FREE_SOURCE) > 0
            && line.sides.is_empty()
            && is_reactor(&last.machine)
            && above.iter().all(single)
    }

    pub(super) fn reactor_layout(&self, line: &Plan) -> Layout {
        let above = &line.main[..line.main.len() - 1];
        let controller = &line.main[above.len()].machine;
        // 上游机器隔一节管排开；最后一台离控制器至少三格，电列不贴炉体。
        let xs: Vec<i32> = (0..above.len() as i32).map(|i| i * 2).collect();
        let east = xs.last().map_or(0, |x| x + 3);
        let home = [east, 0, SOUTH];
        let shift = |d: [i32; 3]| [home[0] + d[0], d[1], home[2] + d[2]];
        let mut pieces: Vec<Piece> = parts(controller)
            .into_iter()
            .map(|(k, d)| (k, shift(d)))
            .collect();
        let mut homes = Vec::new();
        let mut vents = Vec::new();
        let mut arrows = Vec::new();
        if !above.is_empty() {
            // 管子一直铺到第一个进料口正北。
            let pipes = xs.last().map_or(0, |x| x + 1)..=east + 1;
            pieces.extend(pipes.map(|x| ("fluid_pipe".to_owned(), [x, 0, 0])));
        }
        self.row(
            above,
            (&xs, 0, 1, false),
            &mut pieces,
            &mut homes,
            &mut arrows,
        );
        self.flares(above, &xs, 0, &mut pieces, &mut vents);
        // 控制器身后那一列从能量口往南接。
        let column = self.column(controller, 1);
        pieces.extend(
            column
                .into_iter()
                .map(|(k, x, step)| (k.to_owned(), shift([x, 0, step + 1]))),
        );
        homes.push(home);
        let mut plan = Layout {
            pieces,
            homes,
            boiler: None,
            bulk: Vec::new(),
            links: Vec::new(),
            taps: Vec::new(),
            arrows,
            vents,
            boosted: false,
        };
        plan.pumps_last();
        plan
    }
}
