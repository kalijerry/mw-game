//! 一台机器的作业：校准、开题、按秒推进、交结果。

use crate::job::{plan, Distance, Task};
use crate::rig::{Block, Machine, Rig};

/// 每运行这么多秒要校准一次。
pub const CALIBRATE_EVERY: u64 = 1_200;
/// 校准一次要几秒；有噪声时加倍。
pub const CALIBRATE_SECS: u64 = 30;

/// 这一秒发生的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// 用掉一盘题带，开始算。
    Started(Task),
    /// 校准完了。
    Calibrated,
    /// 算完一道题。
    Done(Task),
}

/// 一台机器的全部状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Runner {
    /// 下一道算什么。
    pub task: Task,
    /// 下一道用多大的纠错距离。
    pub distance: Distance,
    /// 在算的题。
    pub running: Option<Task>,
    /// 在算的题还差几秒。
    pub left: u64,
    /// 在算的题一共几秒。
    pub total: u64,
    /// 还能算几秒才要校准。
    pub steady: u64,
    /// 正在校准，还差几秒。
    pub calibrating: u64,
    /// 算完几道。
    pub made: u64,
}

impl Runner {
    /// 专用机算过一道以后就不能再换题。
    pub fn locked(&self, machine: Machine) -> bool {
        machine == Machine::Special && (self.made > 0 || self.running.is_some())
    }

    /// 改下一道算什么；没变、锁了或专用机不解时返回假。
    pub fn set_task(&mut self, machine: Machine, task: Task) -> bool {
        let unsuited = machine == Machine::Special && task == Task::Topic;
        if self.locked(machine) || unsuited || self.task == task {
            return false;
        }
        self.task = task;
        true
    }

    /// 改下一道的纠错距离；没变时返回假。
    pub fn set_distance(&mut self, distance: Distance) -> bool {
        std::mem::replace(&mut self.distance, distance) != distance
    }

    /// 现在为什么停着；在算、在校准或随时能开工时没有。`tapes` 是手头几盘题带。
    pub fn wait(&self, rig: &Rig, tapes: u32) -> Option<Block> {
        let task = self.running.unwrap_or(self.task);
        if let Err(block) = plan(rig, task, self.distance) {
            return Some(block);
        }
        if self.running.is_none() && self.calibrating == 0 && tapes == 0 {
            return Some(Block::Tape);
        }
        (!rig.powered).then_some(Block::Power)
    }

    /// 要不要申请满额电。
    pub fn wants_power(&self, rig: &Rig, tapes: u32) -> bool {
        matches!(self.wait(rig, tapes), None | Some(Block::Power))
    }

    /// 走一整秒。条件不够就原地等着，已经算的不丢。
    pub fn second(&mut self, rig: &Rig, tapes: u32) -> Option<Event> {
        if self.wait(rig, tapes).is_some() {
            return None;
        }
        if self.calibrating > 0 {
            self.calibrating -= 1;
            if self.calibrating > 0 {
                return None;
            }
            self.steady = CALIBRATE_EVERY;
            return Some(Event::Calibrated);
        }
        let Some(task) = self.running else {
            if self.steady == 0 {
                let noisy = u64::from(rig.noise() > 0);
                self.calibrating = CALIBRATE_SECS * (1 + noisy);
                return None;
            }
            let plan = plan(rig, self.task, self.distance).ok()?;
            self.running = Some(self.task);
            (self.left, self.total) = (plan.secs, plan.secs);
            return Some(Event::Started(self.task));
        };
        self.steady = self.steady.saturating_sub(1);
        self.left = self.left.saturating_sub(1);
        if self.left > 0 {
            return None;
        }
        self.running = None;
        self.made += 1;
        Some(Event::Done(task))
    }
}
