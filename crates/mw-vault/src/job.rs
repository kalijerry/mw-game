//! 一个制作任务：预留的原料、待发批次、在加工中的批次。

use std::collections::{BTreeMap, BTreeSet};

use crate::card::{Card, CardBook, CardId, MachineId};
use crate::plan::{Claims, Plan, Res};
use crate::processor::Processor;

/// 制作任务编号。
pub type JobId = u64;

/// 制作任务生命周期状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// 进行中。
    Running,
    /// 已全部完成并结清。
    Done,
    /// 已撤单。
    Cancelled,
}

/// 回流凭据。用任务、批次和输出序号匹配，不依赖同名物品的到达顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Receipt {
    /// 所属任务编号。
    pub job: JobId,
    /// 批次序号。
    pub batch: u64,
    /// 工艺卡输出槽序号。
    pub output: u32,
}

/// 已发出、等待回流的单批加工记录。
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    /// 批次序号。
    pub batch: u64,
    /// 执行的工艺卡编号。
    pub card: CardId,
    /// 实际占用的机器编号；装配卡为 `None`。
    pub machine: Option<MachineId>,
    /// 发出时刻（毫秒，游戏时间）。
    pub start: u64,
    /// 预计到期时刻（毫秒，游戏时间）。
    pub due: u64,
}

/// 尚未全部发出的工艺卡步骤。
#[derive(Clone, Debug)]
pub struct Pending {
    /// 工艺卡编号。
    pub card: CardId,
    /// 剩余待发批次数。
    pub left: u64,
    /// 依赖深度，原料一侧更深。
    pub depth: u32,
}

/// 单个制作任务的运行状态。
#[derive(Clone, Debug)]
pub struct Job {
    /// 任务编号。
    pub id: JobId,
    /// 当前任务状态。
    pub state: State,
    /// 分配给该任务的制作处理器规格。
    pub processor: Processor,
    /// 待发步骤列表（按深度降序、卡号升序排列）。
    pub pending: Vec<Pending>,
    /// 暂存里的原料、中间品与成品。
    pub pool: BTreeMap<Res, u64>,
    /// 正在加工或待回流的批次。
    pub flights: Vec<Flight>,
    /// 下一个分配的批次序号。
    pub next_batch: u64,
}

impl Job {
    /// 按已确认计划与处理器规格创建进行中的制作任务。
    pub fn new(id: JobId, plan: &Plan, processor: Processor) -> Self {
        let mut pending: Vec<Pending> = plan
            .steps
            .iter()
            .map(|s| Pending {
                card: s.card,
                left: s.batches,
                depth: s.depth,
            })
            .collect();
        // 从深到浅，同深度按卡编号。
        pending.sort_by_key(|p| (std::cmp::Reverse(p.depth), p.card));
        Self {
            id,
            state: State::Running,
            processor,
            pending,
            pool: plan.used.clone(),
            flights: Vec::new(),
            next_batch: 0,
        }
    }

    fn has_inputs(&self, card: &Card) -> bool {
        card.inputs
            .iter()
            .all(|i| self.pool.get(&(i.medium, i.key)).copied().unwrap_or(0) >= i.qty)
    }

    /// 在 `now` 时刻尽量发批次。`busy` 是此刻被占用的机器，发出后立即加入。
    pub fn issue(&mut self, now: u64, book: &CardBook, busy: &mut BTreeSet<MachineId>) {
        self.issue_ready(now, book, busy, &BTreeMap::new(), None, &mut Vec::new());
    }

    /// `blocked` 收下原料和并行位都够、只因占用而没发出的机器。除了这些机器空出来，
    /// 只有本任务自己的批次回流才可能让它再发新批次。
    /// `pools` 把卡上的供料口编号展开成它旁边可用的多台真实机器。
    pub(crate) fn issue_ready(
        &mut self,
        now: u64,
        book: &CardBook,
        busy: &mut BTreeSet<MachineId>,
        pools: &BTreeMap<MachineId, Vec<MachineId>>,
        mut claims: Option<&mut Claims>,
        blocked: &mut Vec<MachineId>,
    ) {
        if self.state != State::Running {
            return;
        }
        for idx in 0..self.pending.len() {
            while self.pending[idx].left > 0
                && (self.flights.len() as u32) < self.processor.parallel
            {
                let Some(card) = book.get(self.pending[idx].card) else {
                    break;
                };
                if !self.has_inputs(card) {
                    break;
                }
                let chosen = match card.machine {
                    None => None,
                    Some(key) => {
                        let cands = pools
                            .get(&key)
                            .map(Vec::as_slice)
                            .unwrap_or(std::slice::from_ref(&key));
                        match cands.iter().copied().find(|m| !busy.contains(m)) {
                            Some(m) => Some(m),
                            None => {
                                if cands.is_empty() {
                                    blocked.push(key);
                                } else {
                                    blocked.extend_from_slice(cands);
                                }
                                break;
                            }
                        }
                    }
                };
                let Some(due) = now.checked_add(card.duration_ms) else {
                    break;
                };
                let Some(next) = self.next_batch.checked_add(1) else {
                    break;
                };
                if claims.as_mut().is_some_and(|c| !c.consume(card)) {
                    break;
                }
                for i in &card.inputs {
                    *self.pool.get_mut(&(i.medium, i.key)).unwrap() -= i.qty;
                }
                if let Some(m) = chosen {
                    busy.insert(m);
                }
                let batch = self.next_batch;
                self.next_batch = next;
                self.pending[idx].left -= 1;
                self.flights.push(Flight {
                    batch,
                    card: card.id,
                    machine: chosen,
                    start: now,
                    due,
                });
            }
        }
    }

    /// 是否已无待发批次且无在途批次。
    pub fn finished(&self) -> bool {
        self.pending.iter().all(|p| p.left == 0) && self.flights.is_empty()
    }
}
