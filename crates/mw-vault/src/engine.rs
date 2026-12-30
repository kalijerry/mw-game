//! 制作引擎：确认订单、按游戏时间推进、回流去重、撤单。
//!
//! 结果只依赖调用方给的时刻，不依赖更新频率：`advance` 逐个处理到期事件，
//! 每个事件时刻先结算到期批次，再按任务编号发新批次。
//! 到期时刻和等机器的任务由 `schedule` 登记，一次事件只处理受它影响的任务。
//!
//! 已结束的任务只留最近 [`ENDED_KEPT`] 个，连同各自的操作编号。更早的任务查不到，
//! 重发它的操作编号会被当成新订单。进行中的任务不受限制。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::card::{CardBook, MachineId};
use crate::job::{Job, JobId, Receipt, State};
use crate::media::Medium;
use crate::plan::{expand, Chooser, Claims, Expansion, Plan, Request};
use crate::processor::{Processor, Shortage};
use crate::vault::Stock;

mod external;
mod submit;

#[cfg(test)]
mod oracle;
mod returns;
mod save;
mod schedule;
#[cfg(test)]
mod tests;
use schedule::Schedule;

/// 保留最近多少个已结束的任务。
pub const ENDED_KEPT: usize = 4_096;

/// 机器没按时回流时的等待原因，来自机器自己的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 机器缺电。
    NoPower,
    /// 机器输出口已满。
    OutputFull,
    /// 机器与网络隔离或已不存在。
    Isolated,
    /// 机器正在做另一张订单。
    Busy,
}

/// 提交合成订单失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitError {
    /// 预览有缺口或循环。
    NotConfirmable,
    /// 制作处理器并发或暂存容量不足。
    Capacity(Shortage),
    /// 确认时库存已经变少。
    StockChanged,
}

/// 任务当前在等什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// 当前无超时等待。
    Nothing,
    /// 回流超过卡上时长的 3 倍，附机器的等待原因。任务继续等待，不自动重发。
    Timeout {
        /// 被等待的机器编号。
        machine: MachineId,
        /// 机器上报的停滞原因（若已知）。
        reason: Option<Stall>,
    },
}

// 工艺卡随任务冻结，换卡不改变已经发出的批次。
struct Execution {
    book: CardBook,
    claims: Claims,
    receipts: BTreeSet<Receipt>,
    return_limit: BTreeMap<(Medium, u32), u64>,
    /// 正在等的机器，与 `schedule` 里的登记一致。
    blocked: Vec<MachineId>,
}

/// 自动合成与外部加工任务引擎。
#[derive(Default)]
pub struct Engine {
    /// 引擎持有的工艺卡簿。
    pub book: CardBook,
    jobs: BTreeMap<JobId, Job>,
    ops: BTreeMap<u64, (JobId, Vec<Request>, Processor)>,
    active: BTreeMap<JobId, Execution>,
    /// 进行中的任务最多会退回和产出的总量，用来保证计数不溢出。
    owed: BTreeMap<(Medium, u32), u128>,
    /// 已结束的任务及其操作编号，按结束先后。
    ended: VecDeque<JobId>,
    job_ops: BTreeMap<JobId, u64>,
    schedule: Schedule,
    stalls: BTreeMap<MachineId, Stall>,
    /// 供料口编号映射到它旁边当前可分单的机器编号列表。
    machine_pools: BTreeMap<MachineId, Vec<MachineId>>,
    /// 放不进网络的回流产物，留在这里，不销毁。
    pub overflow: BTreeMap<(Medium, u32), u64>,
    next_job: JobId,
    now: u64,
    /// 加工卡的产物只等外部回执，见 [`Engine::wait_for_machines`]。
    external: bool,
}

impl Engine {
    /// 用指定工艺卡簿创建制作引擎。
    pub fn new(book: CardBook) -> Self {
        Self {
            book,
            ..Self::default()
        }
    }

    /// 按任务编号查询任务状态。
    pub fn job(&self, id: JobId) -> Option<&Job> {
        self.jobs.get(&id)
    }

    /// 标记指定机器当前停滞及原因。
    pub fn stall(&mut self, machine: MachineId, why: Stall) {
        self.stalls.insert(machine, why);
        self.schedule.stall(machine);
    }

    /// 解除指定机器的停滞状态并唤醒等待它的任务。
    pub fn unstall(&mut self, machine: MachineId) {
        if self.stalls.remove(&machine).is_some() {
            self.schedule.unstall(machine);
        }
    }

    /// 更新供料口到真实机器编号列表的映射；名单变化时唤醒正在等待的任务。
    pub fn set_machine_pools(&mut self, pools: BTreeMap<MachineId, Vec<MachineId>>) {
        if self.machine_pools == pools {
            return;
        }
        let mut wake = Vec::new();
        for (&k, v) in &self.machine_pools {
            wake.push(k);
            wake.extend_from_slice(v);
        }
        for (&k, v) in &pools {
            wake.push(k);
            wake.extend_from_slice(v);
        }
        self.machine_pools = pools;
        self.schedule.wake_waiting(wake);
    }

    /// 预览：只读，不扣料、不占位。
    pub fn preview(&self, vault: &dyn Stock, requests: &[Request], chooser: &dyn Chooser) -> Plan {
        expand(&self.book, &vault.available(), requests, chooser)
    }
}
