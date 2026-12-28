//! 工厂排版：只由机器数和种子决定，不看时间和运行环境。
//!
//! 每层若干排，排间一条母线，西端主干把各排、各层接成一张电网。排内按固定节奏放模块，
//! 比例写在 [`Module::at`]：每 4 台机器一条物流线，另按间隔插电池、传送带、流体线和库网。

use mw_coord::{coord, Coord};

/// 相对工厂原点的格子。
pub type Cell = [i32; 3];

/// 原点 `o` 起 `rel` 处的世界格子。
pub fn cell(o: Cell, rel: Cell) -> [Coord; 3] {
    [0, 1, 2].map(|i| coord(o[i] + rel[i]))
}

/// 量完要核对“确实在运转”的位置。
#[derive(Default)]
pub struct Probes {
    pub machines: Vec<[Coord; 3]>,
    pub line_out: Vec<[Coord; 3]>,
    pub belt_out: Vec<[Coord; 3]>,
    pub tanks: Vec<[Coord; 3]>,
    pub vault_out: Vec<[Coord; 3]>,
}

/// 排与排的间距（机器排、母线、空档）。
const PITCH: i32 = 5;
/// 层高。
pub const STOREY: i32 = 5;

/// 一种模块。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Module {
    /// 发电机加一台机器，机器里备料。
    Single,
    /// 原料箱经分叉管喂机器和备料箱，产物经管道进成品箱。
    Line,
    Battery,
    /// 箱子、机械臂、传送带、机械臂、箱子，风车带动。
    Belt,
    /// 取水机经流体管进储罐。
    Fluid,
    /// 盘架、终端、导入口和导出口，货在两口箱子间走库网。
    Vault,
}

impl Module {
    /// 第 `i` 个模块。机器只在 `Single` 和 `Line` 里。
    fn at(i: usize) -> Self {
        match i {
            _ if i % 97 == 11 => Module::Vault,
            _ if i % 41 == 7 => Module::Fluid,
            _ if i % 23 == 5 => Module::Belt,
            _ if i % 16 == 15 => Module::Battery,
            _ if i % 4 == 0 => Module::Line,
            _ => Module::Single,
        }
    }

    pub fn width(self) -> i32 {
        match self {
            Module::Single => 3,
            Module::Line => 9,
            Module::Battery => 1,
            Module::Belt => 8,
            Module::Fluid => 6,
            Module::Vault => 5,
        }
    }

    pub fn machines(self) -> usize {
        usize::from(matches!(self, Module::Single | Module::Line))
    }
}

pub struct Plan {
    /// 模块和它的西端格子。
    pub modules: Vec<(Module, Cell)>,
    pub row_len: i32,
    pub floors: i32,
    pub depth: i32,
}

/// 排出 `n` 台机器。
pub fn plan(n: usize) -> Plan {
    let row_len = ((n as f64).sqrt() as i32 * 2).clamp(64, 256);
    // 层数让占地随规模缓慢增长。
    let floors = match n {
        0..=2_000 => 1,
        2_001..=20_000 => 3,
        _ => 8,
    };
    let per_floor = n.div_ceil(floors as usize);
    let mut modules = Vec::new();
    let (mut count, mut i, mut depth) = (0, 0, 0);
    for floor in 0..floors {
        let (mut x, mut z, mut here) = (0, 3, 0);
        while here < per_floor && count < n {
            let m = Module::at(i);
            if x + m.width() > row_len {
                (x, z) = (0, z + PITCH);
            }
            modules.push((m, [x, floor * STOREY, z]));
            x += m.width() + 1;
            here += m.machines();
            count += m.machines();
            i += 1;
        }
        depth = depth.max(z + 2);
    }
    Plan {
        modules,
        row_len,
        floors,
        depth,
    }
}

impl Plan {
    /// 按排版推出要核对的位置，复测已有存档时不用重摆。
    pub fn probes(&self, origin: Cell) -> Probes {
        let mut out = Probes::default();
        for &(m, [x, y, z]) in &self.modules {
            let at = |dx: i32, dz: i32| cell(origin, [x + dx, y, z + dz]);
            match m {
                Module::Single => out.machines.push(at(2, 0)),
                Module::Line => {
                    out.machines.push(at(4, 0));
                    out.line_out.push(at(6, 0));
                }
                Module::Battery => {}
                Module::Belt => out.belt_out.push(at(6, -1)),
                Module::Fluid => out.tanks.push(at(5, -1)),
                Module::Vault => {
                    let [x, y, z] = at(2, -1);
                    out.vault_out.push([x, y + coord(2), z]);
                }
            }
        }
        out
    }
}
