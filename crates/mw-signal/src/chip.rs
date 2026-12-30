//! 芯片：把一块摆好的电路编译成紧凑的数组，同一张图纸可以有很多份各自运行的副本。
//!
//! 逐步结果与把同样的件摆进 [`Circuit`] 完全相同。图纸里的信号源是输入脚，受控端是输出脚，
//! 都按坐标升序编号。没有动静的芯片不再计算，直到输入变化。

use crate::cells::Slot;
use crate::{driver_ref, net_ref, Cell, Circuit, Op, Part, MAX_DELAY, MAX_LEVEL, NONE};
use std::ops::Range;
use std::sync::Arc;
mod is_idle;

/// 连续这么多步没有元件改主意，延时里就只剩同样的值，之后不会再变。
const SETTLED: u8 = MAX_DELAY + 1;

/// 一张编译好的图纸。
///
/// 读数的下标：0 恒为 0，随后是输入脚、元件，最后是有多个驱动的网。只有一个驱动的网直接用那个驱动的下标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Design {
    parts: Vec<(Cell, Part)>,
    inputs: usize,
    /// 同一种运算的元件排在一起，各占一段。
    runs: Vec<(Op, Range<usize>)>,
    delay: Vec<u8>,
    /// 各元件的后、左、右输入。
    wiring: Vec<[u32; 3]>,
    /// 各元件左右侧是否为延时锁定源（第 0 位左侧，第 1 位右侧）。
    lock_mask: Vec<u8>,
    /// 多驱动的网：各自在 `drivers` 里的一段。
    joins: Vec<Range<usize>>,
    drivers: Vec<u32>,
    /// 各输出脚的六个面。
    outputs: Vec<[u32; 6]>,
}

impl Design {
    /// 编译。件的先后不影响结果；有重复的格、或含有端口件时报错。
    pub fn compile(parts: &[(Cell, Part)]) -> Result<Self, String> {
        let mut parts = parts.to_vec();
        parts.sort_unstable_by_key(|p| p.0);
        if parts.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err("图纸里有重复的格子".into());
        }
        let mut c = Circuit::new();
        for &(cell, part) in &parts {
            if matches!(part, Part::Port { .. }) {
                return Err("图纸里不能有机器或别的芯片".into());
            }
            c.place(cell, Some(part));
        }
        c.settle();

        let at = |cell| c.driver_at(cell).map_or(0, |d| d as usize);
        let mut order: Vec<usize> = Vec::new();
        let mut gates: Vec<(Op, u8, Cell)> = Vec::new();
        for &(cell, part) in &parts {
            match part {
                Part::Source => order.push(at(cell)),
                Part::Gate { op, .. } => gates.push((op, c.drivers.delay[at(cell)], cell)),
                _ => {}
            }
        }
        let inputs = order.len();
        gates.sort_by_key(|g| g.0 as u8);
        order.extend(gates.iter().map(|g| at(g.2)));

        // 从电路核心的编号换到图纸的下标。
        let mut index = vec![0u32; c.value.len()];
        let mut feeders: Vec<Vec<u32>> = vec![Vec::new(); c.nets.len()];
        for (i, &d) in order.iter().enumerate() {
            index[driver_ref(d as u32) as usize] = i as u32 + 1;
            for net in c.drivers.feeds[d] {
                if net != NONE {
                    feeders[net as usize].push(i as u32 + 1);
                }
            }
        }
        let (mut joins, mut drivers) = (Vec::new(), Vec::new());
        for (net, mut by) in feeders.into_iter().enumerate() {
            by.sort_unstable();
            by.dedup();
            index[net_ref(net as u32) as usize] = match by[..] {
                [] => 0,
                [one] => one,
                _ => {
                    let from = drivers.len();
                    drivers.extend(by);
                    joins.push(from..drivers.len());
                    (order.len() + joins.len()) as u32
                }
            };
        }
        let mut runs: Vec<(Op, Range<usize>)> = Vec::new();
        for (i, g) in gates.iter().enumerate() {
            match runs.last_mut() {
                Some((op, range)) if *op == g.0 => range.end = i + 1,
                _ => runs.push((g.0, i..i + 1)),
            }
        }
        let outputs = parts
            .iter()
            .filter_map(|&(cell, _)| match c.cells.get(cell) {
                Slot::Sink(s) => Some(c.sinks.input[s as usize].map(|r| index[r as usize])),
                _ => None,
            });
        Ok(Self {
            inputs,
            runs,
            delay: gates.iter().map(|g| g.1).collect(),
            wiring: order[inputs..]
                .iter()
                .map(|&d| c.drivers.input[d].map(|r| index[r as usize]))
                .collect(),
            lock_mask: order[inputs..]
                .iter()
                .map(|&d| c.drivers.side_lock_mask[d])
                .collect(),
            joins,
            drivers,
            outputs: outputs.collect(),
            parts,
        })
    }

    /// 图纸上的件，按坐标升序。
    pub fn parts(&self) -> &[(Cell, Part)] {
        &self.parts
    }

    /// 输入脚数。
    pub fn inputs(&self) -> usize {
        self.inputs
    }

    /// 输出脚数。
    pub fn outputs(&self) -> usize {
        self.outputs.len()
    }

    /// 元件数。
    pub fn gates(&self) -> usize {
        self.delay.len()
    }
}

/// 一份运行中的芯片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    design: Arc<Design>,
    value: Vec<u8>,
    goal: Vec<u8>,
    /// 延时队列，每四位是一步后的输出，低位在前。
    pipe: Vec<u32>,
    /// 各元件上一拍结束时是否被侧面强信号锁定。
    locked: Vec<bool>,
    /// 已经连续多少步没有元件改主意。
    still: u8,
}

/// 算一段同种元件，返回有没有元件改主意。
#[inline(always)]
fn sweep(
    value: &[u8],
    wiring: &[[u32; 3]],
    delay: &[u8],
    goal: &mut [u8],
    pipe: &mut [u32],
    eval: impl Fn(u8, u8, u8, u8) -> u8,
) -> bool {
    let mut moved = 0;
    let state = goal.iter_mut().zip(pipe);
    for ((input, delay), (goal, pipe)) in wiring.iter().zip(delay).zip(state) {
        let [a, l, r] = input.map(|r| value[r as usize]);
        let level = eval(a, l, r, *goal);
        moved |= level ^ *goal;
        *goal = level;
        *pipe = (*pipe >> 4) | (u32::from(level) << (4 * (delay - 1)));
    }
    moved != 0
}

impl Chip {
    /// 按图纸新做一份，全部强度为 0。
    pub fn new(design: Arc<Design>) -> Self {
        let gates = design.gates();
        Self {
            value: vec![0; 1 + design.inputs + gates + design.joins.len()],
            goal: vec![0; gates],
            pipe: vec![0; gates],
            locked: vec![false; gates],
            still: 0,
            design,
        }
    }

    /// 图纸。
    pub fn design(&self) -> &Arc<Design> {
        &self.design
    }

    /// 设置一个输入脚的强度，超过上限按上限算，下一步起生效。没有这个脚时不起作用。
    pub fn set_input(&mut self, pin: usize, level: u8) {
        if pin >= self.design.inputs {
            return;
        }
        let level = level.min(MAX_LEVEL);
        if std::mem::replace(&mut self.value[pin + 1], level) != level {
            self.still = 0;
        }
    }

    /// 一个输出脚的强度，没有这个脚时为 0。
    pub fn output(&self, pin: usize) -> u8 {
        let faces = self.design.outputs.get(pin).copied().unwrap_or_default();
        faces
            .map(|r| self.value[r as usize])
            .into_iter()
            .fold(0, u8::max)
    }
}
