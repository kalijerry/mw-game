//! 比较器/相减器背面读数：仅供 [`Op::Compare`] 和 [`Op::Subtract`] 读取，
//! 不向信号线或受控端供电，避免漏斗、箱子或合成器误触发邻格。

use crate::cells::{next, Slot, FACES};
use crate::{Cell, Circuit, Op, Part, MAX_LEVEL, NONE};

impl Circuit {
    /// 设置 `cell` 供背面比较器/相减器读取的强度（0 表示移除，超过上限按 [`MAX_LEVEL`] 算）。
    /// 若数值变化，仅唤醒背面朝向该格的比较器/相减器。
    pub fn set_meter(&mut self, cell: Cell, level: u8) {
        let clamped = level.min(MAX_LEVEL);
        let old = self.meters.get(&cell).copied().unwrap_or(0);
        if old == clamped {
            return;
        }
        if clamped == 0 {
            self.meters.remove(&cell);
        } else {
            self.meters.insert(cell, clamped);
        }
        if !self.edits.is_empty() {
            self.settle();
        }
        for (f, offset) in FACES.iter().enumerate() {
            let n = next(cell, f);
            if offset[1] != 0 {
                continue;
            }
            if let Slot::Driver(d) = self.cells.get(n) {
                let part = self.drivers.part[d as usize];
                if let Part::Gate { op, dir, .. } = part {
                    if matches!(op, Op::Compare | Op::Subtract) && dir.turned(2).from(n) == cell {
                        self.mark_driver(d);
                    }
                }
            }
        }
    }

    /// 查询 `cell` 当前的比较器只读强度。
    pub fn meter(&self, cell: Cell) -> u8 {
        self.meters.get(&cell).copied().unwrap_or(0)
    }

    /// 当元件为比较器或相减器且背面未连接导线/驱动件时，读取背面格的容器/雕像强度。
    #[inline]
    pub(crate) fn meter_back(&self, i: usize, input: [u32; 3]) -> u8 {
        if input[0] != NONE || !matches!(self.drivers.op[i], Op::Compare | Op::Subtract) {
            return self.value[input[0] as usize];
        }
        let Part::Gate { dir, .. } = self.drivers.part[i] else {
            return 0;
        };
        self.meters
            .get(&dir.turned(2).from(self.drivers.cell[i]))
            .copied()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Circuit, Dir, Op, Part, MAX_LEVEL};

    #[test]
    fn meter_feeds_only_comparator_back_input_and_matches_sweep() {
        let mut c = Circuit::new();
        let src = [0, 0, 0];
        let comp = [1, 0, 0];
        let sub = [0, 0, 1];
        let wire = [0, 0, -1];
        let sink = [-1, 0, 0];
        let side = [1, 0, 1];
        c.place(
            comp,
            Some(Part::Gate {
                op: Op::Compare,
                dir: Dir::East,
                delay: 1,
            }),
        );
        c.place(
            sub,
            Some(Part::Gate {
                op: Op::Subtract,
                dir: Dir::South,
                delay: 1,
            }),
        );
        c.place(wire, Some(Part::Wire { color: 0 }));
        c.place(sink, Some(Part::Sink));
        c.place(side, Some(Part::Source));
        c.set_source(side, 2);
        c.set_meter(src, 5);
        for _ in 0..4 {
            c.step();
        }
        assert_eq!(c.level(comp), 5, "比较器背面读到 5，高于侧输入 2");
        assert_eq!(c.level(sub), 3, "相减器背面读到 5 减去东侧输入 2 输出 3");
        assert_eq!(c.level(wire), 0, "读数不得直接驱动导线");
        assert_eq!(c.level(sink), 0, "读数不得直接触发受控端");
        c.set_source(side, 6);
        for _ in 0..4 {
            c.step();
        }
        assert_eq!(c.level(comp), 0, "侧输入 6 高于背面 5 时比较器归零");
        c.set_meter(src, MAX_LEVEL + 5);
        c.enter_sweep();
        for _ in 0..4 {
            c.step();
        }
        assert_eq!(c.level(comp), MAX_LEVEL);
        assert_eq!(c.level(sub), MAX_LEVEL - 6);
        c.set_meter(src, 0);
        for _ in 0..4 {
            c.step();
        }
        assert_eq!(c.level(comp), 0);
        assert_eq!(c.level(sub), 0);
    }
}
