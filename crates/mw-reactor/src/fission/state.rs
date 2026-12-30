//! 裂变堆芯运行时状态、元件装卸、手动停堆与事件时间查询。
use super::*;
mod advance_with_steam;
use advance_with_steam::bit;

/// 5×5 裂变堆芯的运行时状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Core {
    pub(super) layout: Layout,
    pub(super) life: [[u64; COLS]; ROWS],
    pub(super) mode: Mode,
    pub(super) manual_stop: bool,
    pub(super) shell_x24: i64,
    pub(super) half_mu: bool,
    /// 已失效的冷却剂缓存块，按 `行 * COLS + 列` 一位一格。
    pub(super) spent_coolant: u32,
}

/// 一次推进的电量、模式与事件汇总。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// 本次推进产出能量（毫单位）。
    pub energy_mu: u64,
    /// 推进结束后的运行模式。
    pub mode: Mode,
    /// 推进过程中依次触发的状态事件。
    pub events: Vec<Event>,
    /// Cooling left unused because heat cannot go below zero.
    pub discarded_cooling_x24: u128,
    /// 蒸汽口从堆壳取走的热（1/24 毫热）。
    pub steam_heat_x24: u64,
}

/// 推进期间触发的堆芯状态变化事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// 堆温达到降功率线，从满功率切入降功率。
    Derated,
    /// 堆温回落至恢复线，从降功率恢复满功率。
    Recovered,
    /// 堆温达到停堆线，自动停堆。
    Stopped,
    /// 堆温回落至重启线，从停堆恢复满功率。
    Restarted,
    /// 指定格子的可损耗元件耗尽。
    RodSpent {
        /// 元件所在行索引。
        row: u8,
        /// 元件所在列索引。
        col: u8,
    },
    /// 自动停堆时棋盘内没有任何散热片。
    NoCooling,
}

impl Core {
    /// Placed rods start fresh. A spent rod occupies its cell until removed.
    pub fn new(layout: Layout) -> Self {
        let life = layout
            .cells
            .map(|row| row.map(|c| if c.wears() { ROD_LIFE_HALF_MS } else { 0 }));
        Self {
            layout,
            life,
            mode: Mode::Full,
            manual_stop: false,
            shell_x24: 0,
            half_mu: false,
            spent_coolant: 0,
        }
    }

    /// 在空格或已有 [`Cell::Rod`] 的位置装入指定剩余寿命的燃料棒；越界或超上限时忽略。
    pub fn load_rod(&mut self, row: usize, col: usize, life_half_ms: u64) {
        if row >= ROWS || col >= COLS || life_half_ms > ROD_LIFE_HALF_MS {
            return;
        }
        if matches!(self.layout.cells[row][col], Cell::Empty | Cell::Rod) {
            self.layout.cells[row][col] = Cell::Rod;
            self.life[row][col] = life_half_ms;
        }
    }

    /// 把堆芯井的一格换成 `cell`。放燃料棒时：格里原来不是燃料棒，或 `fresh`（玩家刚把这格重放过），
    /// 就装一根全新的；原样还是燃料棒且没重放就保留寿命（含耗尽的）。别的方块清掉这格的寿命。
    pub fn place(&mut self, row: usize, col: usize, cell: Cell, fresh: bool) {
        if row >= ROWS || col >= COLS {
            return;
        }
        let changed = self.layout.cells[row][col] != cell;
        // 缓存块重放或换成别的方块后重新可用。
        if cell != Cell::Coolant || self.layout.cells[row][col] != Cell::Coolant || fresh {
            self.spent_coolant &= !bit(row, col);
        }
        self.layout.cells[row][col] = cell;
        if !cell.wears() {
            self.life[row][col] = 0;
        } else if changed || fresh {
            self.life[row][col] = ROD_LIFE_HALF_MS;
        }
        // 加固板数量变了，堆壳容量与四条温度线跟着变：把热量夹回容量，模式追到新的线上。
        self.shell_x24 = self
            .shell_x24
            .min(capacity_mheat(self.layout.plates()) * 24);
        let mut dropped = Vec::new();
        for _ in 0..3 {
            self.transition(&mut dropped);
        }
    }

    /// 取出已耗尽的燃料棒并清空该格，成功移除时返回 `true`。
    pub fn take_spent(&mut self, row: usize, col: usize) -> bool {
        if row >= ROWS
            || col >= COLS
            || !self.layout.cells[row][col].is_rod()
            || self.life[row][col] != 0
        {
            return false;
        }
        self.layout.cells[row][col] = Cell::Empty;
        true
    }

    /// 设置或解除手动停堆；状态变化时按当前堆壳热量重算运行模式。
    pub fn set_manual_stop(&mut self, stop: bool) {
        if self.manual_stop == stop {
            return;
        }
        self.manual_stop = stop;
        self.mode = if stop || self.shell_x24 >= self.layout.lines().stop {
            Mode::Stopped
        } else if self.shell_x24 >= self.layout.lines().high {
            Mode::Derated
        } else {
            Mode::Full
        };
    }

    /// 这一格是不是已经吸满失效的冷却剂缓存块。
    pub fn coolant_spent(&self, row: usize, col: usize) -> bool {
        row < ROWS && col < COLS && self.spent_coolant & bit(row, col) != 0
    }

    /// 堆壳热到降功率线时，按行列顺序用掉还没失效的缓存块，直到热量回到线下。
    fn absorb_coolant(&mut self) {
        let high = self.layout.lines().high;
        for row in 0..ROWS {
            for col in 0..COLS {
                if self.shell_x24 < high {
                    return;
                }
                if self.layout.cells[row][col] == Cell::Coolant && !self.coolant_spent(row, col) {
                    self.shell_x24 = (self.shell_x24 - COOLANT_MHEAT * 24).max(0);
                    self.spent_coolant |= bit(row, col);
                }
            }
        }
    }
    /// 当前运行模式。
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// 当前堆壳热量（毫热，向下取整）。
    pub fn shell_mheat(&self) -> i64 {
        self.shell_x24 / 24
    }
    /// 当前堆壳热量（`1/24` 毫热）。
    pub fn shell_x24(&self) -> i64 {
        self.shell_x24
    }
    /// 当前棋盘布局的只读引用。
    pub fn layout(&self) -> &Layout {
        &self.layout
    }
    /// 查询指定格子的剩余寿命（`life_half_ms` 单位），越界返回 `None`。
    pub fn life_half_ms(&self, row: usize, col: usize) -> Option<u64> {
        self.life.get(row)?.get(col).copied()
    }
    /// 按当前布局、存活状态和模式计算瞬时速率。
    pub fn current_rates(&self) -> Rates {
        rates(
            &self.layout,
            &self.life.map(|row| row.map(|x| x > 0)),
            self.mode,
        )
    }

    /// `heat` 是每毫秒进堆壳的净热（已减去蒸汽口取走的）。
    fn deadline(&self, heat: i64) -> Option<u64> {
        if self.manual_stop {
            return None;
        }
        let l = self.layout.lines();
        let distance = match self.mode {
            Mode::Full if heat > 0 => Some(l.high - self.shell_x24),
            Mode::Derated if heat > 0 => Some(l.stop - self.shell_x24),
            Mode::Derated if heat < 0 => Some(self.shell_x24 - l.low),
            Mode::Stopped if heat < 0 => Some(self.shell_x24 - l.start),
            _ => None,
        };
        let thermal = distance.map(|v| (v as u64).div_ceil(heat.unsigned_abs()));
        let burn = self.mode.factor();
        if burn == 0 {
            return thermal;
        }
        self.life
            .iter()
            .flatten()
            .copied()
            .filter(|&x| x != 0)
            .map(|x| x.div_ceil(burn))
            .chain(thermal)
            .min()
    }
    /// 不经蒸汽口取热时，距下次模式切换或元件耗尽的毫秒数；无待触发事件时为 `None`。
    pub fn next_event_ms(&self) -> Option<u64> {
        self.next_event_with_steam_ms(0)
    }

    /// 蒸汽口每毫秒最多取 `max_per_ms_x24` 时，最早可能换状态的时刻：取热量在零和上限之间变，
    /// 所以取两头里较早的一个，只会早不会晚。
    pub fn next_event_with_steam_ms(&self, max_per_ms_x24: u64) -> Option<u64> {
        let heat = self.current_rates().shell_heat_x24;
        let cooled = heat.saturating_sub_unsigned(max_per_ms_x24);
        [heat, cooled]
            .into_iter()
            .filter_map(|h| self.deadline(h))
            .min()
    }

    /// 在不使用蒸汽口取热的条件下推进 `dt_ms` 毫秒。
    pub fn advance(&mut self, dt_ms: u64) -> Step {
        self.advance_with_steam(dt_ms, SteamDraw::default())
    }
}
