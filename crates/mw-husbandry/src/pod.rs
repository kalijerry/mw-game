//! 生物档案定义与生物模拟舱的确定性周期推进。

use mw_genome::{Accum, Space};
use std::collections::BTreeMap;

/// 生物档案中的单项掉落定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drop {
    /// 掉落物品 ID。
    pub item: String,
    /// 每周期千分件速率。
    pub rate_milli: u32,
    /// 是否可在生物模拟舱中模拟产出。
    pub simulable: bool,
}

/// 采样取得的生物档案及其掉落表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    /// 生物档案标识。
    pub id: String,
    /// 关联的掉落条目列表。
    pub drops: Vec<Drop>,
}
impl Archive {
    /// 返回不可在生物模拟舱中模拟产出的掉落物品 ID。
    pub fn unsimulable(&self) -> Vec<&str> {
        self.drops
            .iter()
            .filter(|d| !d.simulable)
            .map(|d| d.item.as_str())
            .collect()
    }
}

/// 生物模拟舱的运行参数定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PodDef {
    /// 单个模拟周期时长（毫秒）。
    pub cycle_ms: u64,
    /// 所需功率（瓦）。
    pub power_w: u32,
    /// 每周期消耗的培养基物品 ID。
    pub medium_item: String,
    /// 每周期消耗的培养基微份数。
    pub medium_micro: u32,
}

/// 生物模拟舱推进时访问的供电、输出空间与培养基扣除接口。
pub trait PodIo {
    /// 当前可用功率（瓦）。
    fn power_w(&self) -> u32;
    /// 输出容器空间查询视图。
    fn space(&self) -> &dyn Space;
    /// 尝试扣除指定微份数的培养基，成功返回 `true`。
    fn take_medium(&mut self, item: &str, micro: u32) -> bool;
}

/// 生物模拟舱无法继续推进的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PodStall {
    /// 未装入有效生物档案。
    NoArchive,
    /// 供电不足。
    Power {
        /// 当前可用功率（瓦）。
        have: u32,
        /// 所需功率（瓦）。
        need: u32,
    },
    /// 培养基不足。
    Medium {
        /// 缺少的培养基物品 ID。
        item: String,
        /// 缺少的微份数。
        missing_micro: u32,
    },
    /// 输出空间不足，记录 `(物品 ID, 缺口数量)`。
    Space(Vec<(String, u32)>),
}

/// 单次 [`Pod::advance_to`] 调用的结果汇总。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PodReport {
    /// 本次推进产出的物品列表 `(物品 ID, 数量)`。
    pub produced: Vec<(String, u32)>,
    /// 本次推进消耗的电量积分（瓦·毫秒）。
    pub power_ms: u64,
    /// 若中途受阻，记录停滞原因。
    pub stall: Option<PodStall>,
}

/// 生物模拟舱运行时状态（已扣除培养基时会预留当前周期直至完成）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pod {
    pub(crate) archive: Option<String>,
    // A successful take reserves this cycle even when there is no output space.
    pub(crate) paid: Option<String>,
    pub(crate) running: bool,
    pub(crate) at: u64,
    pub(crate) progress: u64,
    pub(crate) accs: BTreeMap<String, Accum>,
}
impl Pod {
    /// 创建一个未装入档案的空闲生物模拟舱。
    pub fn new() -> Self {
        Self::default()
    }
    /// 装入或卸下当前目标生物档案（已预留周期完成前仍沿用原档案）。
    pub fn set_archive(&mut self, a: Option<String>) {
        self.archive = a;
    }
    /// 查询指定产物在累积器中的余量。
    pub fn remainder(&self, item: &str) -> u32 {
        self.accs.get(item).map_or(0, |a| a.rem)
    }
    fn prepare<'a>(
        &mut self,
        def: &PodDef,
        archives: &'a [Archive],
        io: &mut dyn PodIo,
    ) -> Result<&'a Archive, PodStall> {
        let id = self
            .paid
            .as_ref()
            .or(self.archive.as_ref())
            .ok_or(PodStall::NoArchive)?;
        let a = archives
            .iter()
            .find(|a| &a.id == id)
            .ok_or(PodStall::NoArchive)?;
        let have = io.power_w();
        if have < def.power_w {
            return Err(PodStall::Power {
                have,
                need: def.power_w,
            });
        }
        if self.running {
            return Ok(a);
        }
        if self.paid.is_none() {
            if !io.take_medium(&def.medium_item, def.medium_micro) {
                return Err(PodStall::Medium {
                    item: def.medium_item.clone(),
                    missing_micro: def.medium_micro,
                });
            }
            self.paid = Some(a.id.clone());
        }
        let need: Vec<_> =
            a.drops
                .iter()
                .filter(|d| d.simulable)
                .filter_map(|d| {
                    let n = self.accs.get(&d.item).copied().unwrap_or_default().peek(
                        d.rate_milli,
                        100,
                        1,
                    );
                    (n > 0).then_some((d.item.as_str(), n))
                })
                .collect();
        let short = io.space().short_by(&need);
        if !short.is_empty() {
            return Err(PodStall::Space(short));
        }
        self.running = true;
        Ok(a)
    }
    /// 将生物模拟舱推进到 `now_ms`，返回产出、耗电积分及受阻原因。
    pub fn advance_to(
        &mut self,
        now_ms: u64,
        def: &PodDef,
        archives: &[Archive],
        io: &mut dyn PodIo,
    ) -> PodReport {
        let mut report = PodReport::default();
        // Do not pay for the next cycle at a boundary with no elapsed time.
        while self.at < now_ms {
            let a = match self.prepare(def, archives, io) {
                Ok(a) => a,
                Err(why) => {
                    self.at = now_ms;
                    report.stall = Some(why);
                    break;
                }
            };
            let duration = def.cycle_ms.max(1);
            let delta = (now_ms - self.at).min(duration.saturating_sub(self.progress));
            self.progress += delta;
            self.at += delta;
            report.power_ms = report
                .power_ms
                .saturating_add(delta.saturating_mul(u64::from(def.power_w)));
            if self.progress >= duration {
                for drop in a.drops.iter().filter(|d| d.simulable) {
                    let n = self.accs.entry(drop.item.clone()).or_default().add(
                        drop.rate_milli,
                        100,
                        1,
                    );
                    if n == 0 {
                        continue;
                    }
                    if let Some((_, total)) =
                        report.produced.iter_mut().find(|(id, _)| id == &drop.item)
                    {
                        *total = total.saturating_add(n);
                    } else {
                        report.produced.push((drop.item.clone(), n));
                    }
                }
                self.progress = 0;
                self.paid = None;
                self.running = false;
            }
        }
        report
    }
}
