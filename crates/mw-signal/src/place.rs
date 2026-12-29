//! 从 `lib` 拆出：`place`、`part`、`set_source` 等。

use super::*;

impl Circuit {
    /// 在 `cell` 摆上一件，`None` 是拆掉。同一步内多次改同一格以最后一次为准，下一步开始时一起生效。
    /// 元件换成另一种元件（例如改延时）时保留当前输出；摆上与现有相同的件没有效果。
    /// 拆掉再摆回来是一件新的，不沿用原来的状态，与两次改动之间有没有生效过无关。
    pub fn place(&mut self, cell: Cell, part: Option<Part>) {
        let now = self.part(cell);
        if now == part {
            return;
        }
        // 元件或信号源原地换成元件，输出接着用。
        let kept = matches!(now, Some(Part::Gate { .. } | Part::Source))
            && matches!(part, Some(Part::Gate { .. }));
        let anew = !kept || self.edits.get(&cell).is_some_and(|e| e.anew);
        // 信号线自己没有状态，拆了又摆回等于没动。
        let stateless = matches!(part, None | Some(Part::Wire { .. }));
        if self.placed(cell) == part && (stateless || !anew) {
            self.edits.remove(&cell);
        } else {
            self.edits.insert(cell, Edit { part, anew });
        }
    }

    /// `cell` 上的件，已算上还没生效的摆放。
    pub fn part(&self, cell: Cell) -> Option<Part> {
        match self.edits.get(&cell) {
            Some(e) => e.part,
            None => self.placed(cell),
        }
    }

    /// 设置信号源的强度，超过上限按上限算，下一步起生效。`cell` 上不是信号源时返回假。
    pub fn set_source(&mut self, cell: Cell, level: u8) -> bool {
        if self.edits.contains_key(&cell) {
            self.settle();
        }
        let Some(d) = self.driver_at(cell) else {
            return false;
        };
        if self.drivers.part[d as usize] != Part::Source {
            return false;
        }
        self.drive(d, level.min(MAX_LEVEL));
        true
    }

    /// 设置比较/相减元件的外部背面模拟强度（0–15），变化时标记重算。非比较/相减元件返回假。
    pub fn set_back_analog(&mut self, cell: Cell, level: u8) -> bool {
        if self.edits.contains_key(&cell) {
            self.settle();
        }
        let Some(d) = self.driver_at(cell) else {
            return false;
        };
        let i = d as usize;
        if !matches!(self.drivers.op[i], Op::Compare | Op::Subtract) {
            return false;
        }
        let level = level.min(MAX_LEVEL);
        if std::mem::replace(&mut self.drivers.back_analog[i], level) != level {
            self.mark_driver(d);
        }
        true
    }

    /// 比较/相减元件当前的外部背面模拟强度（0–15）。
    pub fn back_analog(&self, cell: Cell) -> u8 {
        match self.driver_at(cell) {
            Some(d) => self.drivers.back_analog[d as usize],
            None => 0,
        }
    }

    /// 该格延时元件当前是否被侧面延时/比较强信号锁定。
    pub fn is_locked(&self, cell: Cell) -> bool {
        match self.driver_at(cell) {
            Some(d) => self.drivers.locked[d as usize],
            None => false,
        }
    }

    /// `cell` 当前的强度：信号线是网的强度，元件和信号源是输出，受控端是输入，端口是最强的输入，空格是 0。
    pub fn level(&self, cell: Cell) -> u8 {
        match self.cells.get(cell) {
            cells::Slot::Empty => 0,
            cells::Slot::Wire(n) => self.value[net_ref(n) as usize],
            cells::Slot::Driver(d) => self.value[driver_ref(d) as usize],
            cells::Slot::Sink(s) => self.sinks.level[s as usize],
            cells::Slot::Port(p) => self.strongest_input(p),
        }
    }

    /// 读数。
    pub fn stats(&self) -> Stats {
        Stats {
            nets: self.nets.len().saturating_sub(1) - self.net_free.len(),
            drivers: self.drivers.cell.len() - self.drivers.free.len(),
            sinks: self.sinks.cell.len() - self.sinks.free.len(),
            evaluated: self.evaluated,
            sweeping: self.sweeping,
        }
    }

    /// 已生效的全部件，按坐标升序。
    pub fn parts(&self) -> Vec<(Cell, Part)> {
        let mut out: Vec<_> = self
            .cells
            .iter()
            .filter_map(|c| Some((c, self.placed(c)?)))
            .collect();
        out.sort_unstable_by_key(|(c, _)| *c);
        out
    }
}
