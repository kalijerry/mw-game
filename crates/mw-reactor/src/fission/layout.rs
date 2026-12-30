//! 裂变堆芯 5×5 棋盘元件定义与发电/发热/散热速率计算。
use super::{Lines, Mode, COLS, ROWS};

/// 棋盘单个格子里可放置的元件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cell {
    /// 空格。
    #[default]
    Empty,
    /// 不锈钢包壳燃料棒。
    Rod,
    /// 慢化块：给相邻燃料棒加发电，不额外加发热。
    Moderator,
    /// 散热片：分摊并吸收相邻燃料棒的发热，余量可冷却堆壳。
    Sink,
    /// 堆壳加固板：占一格，不发电，给堆壳加容量。
    Plating,
    /// 冷却剂缓存块：占一格，堆壳热到降功率线时一次吸走至多 600 热，之后失效。
    Coolant,
    /// 锆包壳燃料棒：中子吃得少，同样的热出更多电。
    ZircRod,
    /// 核级石墨慢化块：给相邻燃料棒加的电比慢化块多，热也多。
    Graphite,
    /// 碳化硼控制棒：压住相邻燃料棒的热，会和燃料棒一样烧完。
    ControlBoron,
    /// 铪控制棒：作用同碳化硼，不会烧完。
    ControlHafnium,
    /// 含硼屏蔽块：给堆壳加的容量是加固板的两倍。
    Shield,
}

/// 不锈钢包壳燃料棒无邻格加成时的基础发电量（满功率单位/秒；计入 `power_x2` 时按模式倍率折算为半单位/秒）。
pub const STEEL_ROD_POWER: u64 = 20;
/// 锆包壳燃料棒无邻格加成时的基础发电量（同 [`STEEL_ROD_POWER`]）。
pub const ZIRC_ROD_POWER: u64 = 24;
/// 控制棒压过的燃料棒，发热不会低于这个数。
pub const CONTROLLED_HEAT_FLOOR: u64 = 6;

impl Cell {
    /// 是不是燃料棒。
    pub fn is_rod(self) -> bool {
        matches!(self, Self::Rod | Self::ZircRod)
    }

    /// 会不会随运行烧完。
    pub fn wears(self) -> bool {
        self.is_rod() || self == Self::ControlBoron
    }
}

/// 裂变堆芯棋盘布局。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// 按 `[行][列]` 排列的棋盘元件。
    pub cells: [[Cell; COLS]; ROWS],
}

/// 给定布局、存活掩码和运行模式下的瞬时功率、发热与散热速率。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Rates {
    /// 当前模式总发电速率（半单位/秒，即满功率 `单位/秒 × mode.factor()`）。
    pub power_x2: u64,
    /// 当前模式净进入堆壳的热速率（`1/24` 热/秒）；负值表示散热片净冷却堆壳。
    pub shell_heat_x24: i64,
    /// Full-power rate per live rod, even when the board is derated.
    pub rod_power: [[u64; COLS]; ROWS],
    /// 每根在运行燃料棒的满功率发热速率（热/秒），不受降功率影响。
    pub rod_heat: [[u64; COLS]; ROWS],
    /// Heat absorbed, rounded down. Use sink_x24 to retain fractions.
    pub sink_load: [[u64; COLS]; ROWS],
    /// 每块散热片实际吸收的热速率（`1/24` 热/秒，上限 `240`）。
    pub sink_x24: [[u64; COLS]; ROWS],
}

fn neighbors(r: usize, c: usize) -> impl Iterator<Item = (usize, usize)> {
    [
        (r.wrapping_sub(1), c),
        (r + 1, c),
        (r, c.wrapping_sub(1)),
        (r, c + 1),
    ]
    .into_iter()
    .filter(|&(x, y)| x < ROWS && y < COLS)
}

impl Layout {
    /// 加固容量的份数：加固板一份，含硼屏蔽块两份。
    pub fn plates(&self) -> usize {
        self.cells
            .iter()
            .flatten()
            .map(|&c| match c {
                Cell::Plating => 1,
                Cell::Shield => 2,
                _ => 0,
            })
            .sum()
    }
    /// 当前加固份数对应的四条温度阈值线。
    pub fn lines(&self) -> Lines {
        Lines::for_plates(self.plates())
    }
    /// 返回会随运行损耗的元件（燃料棒与碳化硼控制棒）初始存活掩码。
    pub fn live_rods(&self) -> [[bool; COLS]; ROWS] {
        self.cells.map(|row| row.map(Cell::wears))
    }
}

/// 按棋盘布局、存活掩码和运行模式计算发电、发热及散热速率。
pub fn rates(layout: &Layout, live: &[[bool; COLS]; ROWS], mode: Mode) -> Rates {
    let mut res = Rates::default();
    let active = |x: usize, y: usize| layout.cells[x][y].is_rod() && live[x][y];
    let is_sink = |&(x, y): &(usize, usize)| layout.cells[x][y] == Cell::Sink;
    for r in 0..ROWS {
        for c in 0..COLS {
            if !active(r, c) {
                continue;
            }
            let k = neighbors(r, c).filter(|&(x, y)| active(x, y)).count() as u64;
            let m = neighbors(r, c)
                .filter(|&(x, y)| layout.cells[x][y] == Cell::Moderator)
                .count() as u64;
            let count = |kind| {
                neighbors(r, c)
                    .filter(|&(x, y)| layout.cells[x][y] == kind)
                    .count() as u64
            };
            let g = count(Cell::Graphite);
            let held = count(Cell::ControlHafnium)
                + neighbors(r, c)
                    .filter(|&(x, y)| layout.cells[x][y] == Cell::ControlBoron && live[x][y])
                    .count() as u64;
            let base = if layout.cells[r][c] == Cell::ZircRod {
                ZIRC_ROD_POWER
            } else {
                STEEL_ROD_POWER
            };
            res.rod_power[r][c] = (base + 10 * k + 5 * m + 8 * g).saturating_sub(3 * held);
            res.rod_heat[r][c] = (12 * (1 + k) + 2 * g)
                .saturating_sub(6 * held)
                .max(CONTROLLED_HEAT_FLOOR);
            res.power_x2 += res.rod_power[r][c] * mode.factor();
            let heat = res.rod_heat[r][c] * 12 * mode.factor();
            let sinks = neighbors(r, c).filter(is_sink).count() as u64;
            if sinks == 0 {
                res.shell_heat_x24 += heat as i64
            }
            for (x, y) in neighbors(r, c).filter(is_sink) {
                res.sink_x24[x][y] += heat / sinks;
            }
        }
    }
    for r in 0..ROWS {
        for c in 0..COLS {
            if layout.cells[r][c] != Cell::Sink {
                continue;
            }
            let incoming = res.sink_x24[r][c];
            // Excess goes to the shell. Spare capacity cools the shell.
            res.shell_heat_x24 += incoming as i64 - 240;
            res.sink_x24[r][c] = incoming.min(240);
            res.sink_load[r][c] = res.sink_x24[r][c] / 24;
        }
    }
    res
}
