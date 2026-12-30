//! 培养罐与发酵缸的接种、控温、批量耗料与时间推进。

pub use crate::vat_types::{VatIo, VatReport, VatStall};
use crate::{fit_percent, Colony, StrainDef, VatRules};
use mw_genome::Accum;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Batch {
    pub remaining: u64,
    pub power: u32,
    pub outputs: Vec<(String, u32)>,
    pub next: Vec<(String, u32)>,
}

/// 自动培养罐或手工发酵缸的运行状态与余数累积器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vat {
    pub(crate) hand: bool,
    pub(crate) strain: Option<String>,
    pub(crate) colony: Colony,
    pub(crate) target: Option<u8>,
    pub(crate) batch: Option<Batch>,
    pub(crate) accs: BTreeMap<(String, String), Accum>,
    pub(crate) at: u64,
}

fn credit(to: &mut Vec<(String, u32)>, id: &str, n: u32) {
    if n == 0 {
        return;
    }
    if let Some((_, count)) = to.iter_mut().find(|(k, _)| k == id) {
        *count = count.saturating_add(n);
    } else {
        to.push((id.into(), n));
    }
}

impl Vat {
    /// 创建未接种的培养罐；`hand` 为 `true` 时表示手工发酵缸。
    pub fn new(hand: bool) -> Self {
        let mut colony = Colony::inoculated(0);
        colony.amount = 0;
        Self {
            hand,
            strain: None,
            colony,
            target: None,
            batch: None,
            accs: BTreeMap::new(),
            at: 0,
        }
    }
    /// 换缸：手工缸只做一组、用环境温度、不耗电、用时加倍。进行中的批次按原样做完。
    pub fn set_hand(&mut self, hand: bool) {
        self.hand = hand;
    }
    /// 缸停用时只拨时钟：这段时间不产出，菌群不增不减。
    pub fn skip_to(&mut self, now_ms: u64) {
        self.at = self.at.max(now_ms);
        self.colony.at = self.colony.at.max(now_ms);
    }
    /// 是否已经接种。
    pub fn has_strain(&self) -> bool {
        self.strain.is_some()
    }
    /// 在 `now_ms` 时刻接种指定菌种并初始化菌群；已有菌种或时间倒退时返回错误。
    pub fn inoculate(&mut self, strain: &str, now_ms: u64) -> Result<(), String> {
        if self.strain.is_some() || strain.is_empty() || now_ms < self.at {
            return Err("invalid inoculation".into());
        }
        self.strain = Some(strain.into());
        self.at = now_ms;
        self.colony = Colony::inoculated(now_ms);
        Ok(())
    }
    /// 清空当前菌群并移除已接种菌种；存在进行中批次或未接种时返回错误。
    pub fn remove_strain(&mut self) -> Result<String, String> {
        if self.batch.is_some() {
            return Err("batch in progress".into());
        }
        self.colony.amount = 0;
        self.strain.take().ok_or_else(|| "no strain".into())
    }
    /// 设置目标温区档位（截断到 `0..=4`）；`None` 表示跟随环境温区。
    pub fn set_target_temp(&mut self, t: Option<u8>) {
        self.target = t.map(|v| v.min(4));
    }
    /// 返回当前菌群量。
    pub fn colony(&self) -> u32 {
        self.colony.amount
    }
    /// 返回指定菌种与产出物尚未凑满整数份的累积余数。
    pub fn remainder(&self, strain: &str, item: &str) -> u32 {
        self.accs
            .get(&(strain.into(), item.into()))
            .map_or(0, |a| a.rem)
    }
    fn temperature(&self, io: &dyn VatIo) -> u8 {
        if self.hand {
            io.region_temp()
        } else {
            self.target.unwrap_or_else(|| io.region_temp())
        }
    }
    /// 返回当前运行或启动下一批所需的功率，单位为瓦（手工缸恒为 0）。
    pub fn power_need(&self, r: &VatRules, io: &dyn VatIo) -> u32 {
        if self.hand {
            return 0;
        }
        if let Some(b) = &self.batch {
            return b.power;
        }
        let shifts = u32::from(self.temperature(io).abs_diff(io.region_temp()));
        r.base_power_w
            .saturating_add(r.shift_power_w.saturating_mul(shifts))
    }

    fn start(&self, r: &VatRules, d: &StrainDef, io: &mut dyn VatIo) -> Result<Batch, VatStall> {
        let groups = if self.hand {
            1
        } else {
            self.colony.amount / r.group_colony
        };
        if groups == 0 {
            return Err(VatStall::Colony {
                have: self.colony.amount,
                need: r.group_colony,
            });
        }
        let temp = self.temperature(io);
        let fit = fit_percent(temp, d.optimal_temp).ok_or(VatStall::Temp {
            below: d.optimal_temp as i8 - temp as i8,
        })?;
        let power = self.power_need(r, io);
        let have = io.power_w();
        if power > have {
            return Err(VatStall::Power { have, need: power });
        }
        let recipe = &d.recipe;
        let mut outputs = Vec::new();
        let mut next = Vec::new();
        for (item, base) in &recipe.inputs {
            let n = base * groups;
            let have = io.have(item);
            if have < n {
                return Err(VatStall::Input {
                    item: item.clone(),
                    missing: n - have,
                });
            }
        }
        for (item, rate) in &recipe.outputs {
            let mut acc = self
                .accs
                .get(&(d.id.clone(), item.clone()))
                .copied()
                .unwrap_or_default();
            let n = acc.add(rate * groups, fit, 1);
            credit(&mut outputs, item, n);
            next.push((item.clone(), acc.rem));
        }
        for (item, base) in &recipe.inputs {
            if recipe.partial.as_ref() == Some(item) {
                let used = (u64::from(*base) * u64::from(fit) / 100) as u32;
                credit(&mut outputs, item, (base - used) * groups);
            }
        }
        let need: Vec<_> = outputs.iter().map(|(k, n)| (k.as_str(), *n)).collect();
        let shortage = io.space().short_by(&need);
        if !shortage.is_empty() {
            return Err(VatStall::Space(shortage));
        }
        for (item, base) in &recipe.inputs {
            if !io.take(item, base * groups) {
                return Err(VatStall::Input {
                    item: item.clone(),
                    missing: base * groups,
                });
            }
        }
        let remaining = recipe.duration_ms * if self.hand { r.hand_time_x } else { 1 };
        Ok(Batch {
            remaining,
            power,
            outputs,
            next,
        })
    }

    fn tick(&mut self, at: u64, r: &VatRules, io: &dyn VatIo) {
        if self.hand {
            self.colony.at = self.colony.at.max(at);
        } else {
            self.colony
                .advance_to(at, io.nutrient_supplied(), r.colony_cap);
        }
        self.at = at;
    }

    /// 将培养罐推进到 `now_ms`，按菌群变化节点尝试起批并返回产出与停滞报告。
    pub fn advance_to(&mut self, now_ms: u64, r: &VatRules, io: &mut dyn VatIo) -> VatReport {
        let mut report = VatReport::default();
        if now_ms < self.at {
            return report;
        }
        let Some(d) = r
            .strains
            .iter()
            .find(|d| Some(&d.id) == self.strain.as_ref())
        else {
            self.at = now_ms;
            report.stall = Some(VatStall::NoStrain);
            return report;
        };
        self.tick(self.at, r, io);
        loop {
            if self.batch.is_none() {
                match self.start(r, d, io) {
                    Ok(batch) => self.batch = Some(batch),
                    Err(reason) => {
                        if !self.hand {
                            if let Some(delta) = self
                                .colony
                                .change_after(r.colony_cap)
                                .filter(|&v| v <= now_ms - self.at)
                            {
                                self.tick(self.at + delta, r, io);
                                continue;
                            }
                        }
                        self.tick(now_ms, r, io);
                        report.stall = Some(reason);
                        break;
                    }
                }
            }
            let b = self.batch.as_mut().unwrap();
            let have = io.power_w();
            if have < b.power {
                report.stall = Some(VatStall::Power {
                    have,
                    need: b.power,
                });
                self.tick(now_ms, r, io);
                break;
            }
            let elapsed = b.remaining.min(now_ms - self.at);
            b.remaining -= elapsed;
            report.power_ms = report
                .power_ms
                .saturating_add(elapsed.saturating_mul(u64::from(b.power)));
            self.tick(self.at + elapsed, r, io);
            if self.batch.as_ref().unwrap().remaining > 0 {
                break;
            }
            let done = self.batch.take().unwrap();
            for (id, n) in done.outputs {
                credit(&mut report.produced, &id, n);
            }
            for (id, rem) in done.next {
                self.accs.insert((d.id.clone(), id), Accum { rem });
            }
        }
        report
    }
}
