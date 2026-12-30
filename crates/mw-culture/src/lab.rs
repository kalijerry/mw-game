//! 实验室作业队列的校验、扣料与时间推进。

use crate::{Ctx, Done, JobKind, JobSpec, LabRules, Order, StallReason, SubmitErr};
use mw_genome::{KeyedRoller, Space};
use std::collections::VecDeque;

/// 实验室推进时与宿主交互的供电、空间和耗材接口。
pub trait LabIo {
    /// 返回当前可用功率，单位为瓦。
    fn power_w(&self) -> u32;
    /// 返回产物与副产物输出空间的查询接口。
    fn space(&self) -> &dyn Space;
    /// 扣除指定数量的耗材，成功返回 `true`。
    fn take(&mut self, item: &str, micro: u32) -> bool;
    /// 可选的耗材余量预检接口，供多耗材作业避免部分扣料。
    fn available(&self, _item: &str) -> Option<u32> {
        None
    }
}
/// 单次推进实验室返回的产出与状态报告。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabReport {
    /// 本次推进完成的作业，记录完成时刻与产出结果。
    pub done: Vec<(u64, Done)>,
    /// 本次推进累计消耗的能量（功率乘以游戏毫秒）。
    pub power_ms: u64,
    /// 若作业中途停滞，则记录首要停滞原因。
    pub stall: Option<StallReason>,
    /// 本次推进产出的副产物，记录时刻、标识与数量。
    pub byproducts: Vec<(u64, String, u32)>,
}

/// 按先进先出顺序执行的单类实验室作业队列。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lab {
    pub(crate) kind: JobKind,
    pub(crate) id: u64,
    pub(crate) seed: u64,
    pub(crate) max_queue: u32,
    pub(crate) queue: VecDeque<Order>,
    pub(crate) schema: Option<mw_genome::Schema>,
    pub(crate) result: Option<Done>,
    pub(crate) at: u64,
    pub(crate) serial: u64,
    pub(crate) step: u32,
    pub(crate) paid: usize,
    pub(crate) remaining: u64,
}

impl Lab {
    /// 创建指定作业类型、实例编号、随机种子与队列上限的实验室。
    pub fn new(kind: JobKind, id: u64, seed: u64, max_queue: u32) -> Self {
        Self {
            kind,
            id,
            seed,
            max_queue,
            queue: VecDeque::new(),
            schema: None,
            result: None,
            at: 0,
            serial: 0,
            step: 0,
            paid: 0,
            remaining: 0,
        }
    }
    /// 返回当前队列中尚未完成的作业数量。
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    /// 校验作业指令与设备架构匹配后将其加入队尾。
    pub fn submit(&mut self, o: Order, c: &Ctx) -> Result<(), SubmitErr> {
        if o.kind() != self.kind || self.schema.as_ref().is_some_and(|s| s != c.schema) {
            return Err(SubmitErr::WrongDevice);
        }
        if self.queued() >= self.max_queue as usize {
            return Err(SubmitErr::QueueFull);
        }
        o.validate(c)?;
        self.schema.get_or_insert_with(|| c.schema.clone());
        self.queue.push_back(o);
        Ok(())
    }

    fn start(&mut self, spec: &JobSpec, c: &Ctx, io: &mut dyn LabIo) -> Result<(), StallReason> {
        if self.schema.as_ref() != Some(c.schema) {
            return Err(StallReason::NoIndividual);
        }
        let order = &self.queue[0];
        let pending = spec
            .inputs
            .get(self.paid..)
            .ok_or(StallReason::NoIndividual)?;
        for (item, need) in pending {
            if let Some(have) = io.available(item) {
                if have < *need {
                    return Err(StallReason::Supply {
                        item: item.clone(),
                        missing: need - have,
                    });
                }
            }
        }
        if self.result.is_none() {
            let mut need = vec![(order.output(), 1)];
            need.extend(spec.byproducts.iter().map(|(id, n)| (id.as_str(), *n)));
            if let Some((item, missing)) = io.space().short_by(&need).into_iter().next() {
                return Err(StallReason::Space { item, missing });
            }
        }
        let prepared = if self.result.is_none() {
            let roller = KeyedRoller {
                seed: self.seed,
                subject: self.id,
                event: self.serial,
            };
            Some(
                order
                    .prepare(c, roller)
                    .map_err(|_| StallReason::NoIndividual)?,
            )
        } else {
            None
        };
        // Older hosts expose only take(). Remember all successfully escrowed
        // inputs so a failed later take can be retried without a second charge.
        for (item, n) in pending {
            if !io.take(item, *n) {
                return Err(StallReason::Supply {
                    item: item.clone(),
                    missing: *n,
                });
            }
            self.paid += 1;
        }
        if let Some(done) = prepared {
            self.result = Some(done);
            self.serial = self.serial.wrapping_add(1);
        }
        self.remaining = spec.duration_ms;
        Ok(())
    }

    /// 将实验室队列推进到 `now_ms`，按步扣料并收集产出与停滞信息。
    pub fn advance_to(
        &mut self,
        now_ms: u64,
        r: &LabRules,
        c: &Ctx,
        io: &mut dyn LabIo,
    ) -> LabReport {
        let mut report = LabReport::default();
        if now_ms < self.at {
            return report;
        }
        let Some(spec) = r.specs.iter().find(|v| v.kind == self.kind) else {
            self.at = now_ms;
            report.stall = Some(StallReason::NoIndividual);
            return report;
        };
        while !self.queue.is_empty() {
            let have = io.power_w();
            if have < spec.power_w {
                report.stall = Some(StallReason::Power {
                    have,
                    need: spec.power_w,
                });
                break;
            }
            if self.remaining == 0 {
                if let Err(reason) = self.start(spec, c, io) {
                    report.stall = Some(reason);
                    break;
                }
            }
            let elapsed = self.remaining.min(now_ms - self.at);
            self.at += elapsed;
            self.remaining -= elapsed;
            report.power_ms = report
                .power_ms
                .saturating_add(elapsed.saturating_mul(u64::from(spec.power_w)));
            if self.remaining != 0 {
                break;
            }
            self.paid = 0;
            self.step += 1;
            if self.step >= spec.steps {
                report.done.push((self.at, self.result.take().unwrap()));
                report.byproducts.extend(
                    spec.byproducts
                        .iter()
                        .map(|(k, n)| (self.at, k.clone(), *n)),
                );
                self.queue.pop_front();
                if self.queue.is_empty() {
                    self.schema = None;
                }
                self.step = 0;
            }
        }
        self.at = now_ms;
        report
    }
}
