//! 一座成形催化熔炉的运转：分别从物品口与催化液口取料，做完把合金与残液送到各自的出口。

use crate::catalyst_smelts::CATALYST_SMELTS;
use crate::star_forge_port::Port as Hatch;
use mw_endgame::catalyst::Forge;
use mw_endgame_grid::CatalystUnit;
use mw_power::{Port, Power, PowerClient};

/// 料口不够任何一种时按这种报缺料。
pub(crate) const PLAIN: u8 = 1;
/// 小炉一批的加工功率，单位每秒（暂定）。
pub const CATALYST_POWER: Power = 1_000;
/// 三轴天仪一批的加工功率，单位每秒：做得多，每批摊得少（暂定，待平衡）。
const GIANT_POWER: Power = 300;
/// 每多一批并行，炉内多一只这么大的残液槽，毫升。
const TANK_ML: u64 = 4_000;
/// 口在数组里的序号。
pub(crate) const ITEM_IN: usize = 0;
pub(crate) const ITEM_OUT: usize = 1;
pub(crate) const FLUID_IN: usize = 2;
pub(crate) const RESIDUE_OUT: usize = 3;

/// 一种炼法换成宿主编号后的样子。
#[derive(Clone)]
struct Resolved {
    inputs: Vec<(u32, u32)>,
    output: (u32, u32),
    fluid: u32,
    residue: u32,
    coil: u8,
}

/// 宿主编号；缺任一项的炼法不开工。
#[derive(Clone, Default)]
pub struct CatalystIds {
    /// 与 [`CATALYST_SMELTS`] 同序。
    smelts: Vec<Option<Resolved>>,
}

impl CatalystIds {
    /// 把稳定键换成宿主里的编号。
    pub fn resolve(
        item: impl Fn(&str) -> Option<u32>,
        fluid: impl Fn(&str) -> Option<u32>,
    ) -> Self {
        let one = |s: &crate::catalyst_smelts::CatalystSmelt| {
            let inputs = s.inputs.iter().map(|&(k, n)| Some((item(k)?, n)));
            Some(Resolved {
                inputs: inputs.collect::<Option<_>>()?,
                output: (item(s.output.0)?, s.output.1),
                fluid: fluid(s.fluids[0])?,
                residue: fluid(s.fluids[1])?,
                coil: s.coil,
            })
        };
        Self {
            smelts: CATALYST_SMELTS.iter().map(one).collect(),
        }
    }

    fn get(&self, i: u8) -> Option<&Resolved> {
        self.smelts.get(usize::from(i))?.as_ref()
    }
}

/// 没开工的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalystWait {
    /// 物品口里锭料不够一批。
    Items,
    /// 催化液口不够 1,000 毫升。
    Catalyst,
    /// 残液出口放不下这一批的残液。
    ResidueFull,
    /// 合金还没从出口搬空。
    OutputFull,
}

/// 一座成形熔炉。
pub(crate) struct Row {
    pub unit: CatalystUnit,
    pub hatches: [Hatch; 4],
    /// 能量口的电网下标与端口。
    pub index: Option<usize>,
    pub port: Option<Port>,
    /// 已经结算过产物的批数。
    pub settled: u32,
    /// 做好了还放不进出口的合金。
    pub owed: u32,
    /// 在炼（或上一批炼）的是哪种，[`CATALYST_SMELTS`] 里的下标。
    pub smelt: u8,
    pub installed_regen: u32,
    /// 成形结构里的线圈档位。
    pub coil: u8,
    /// 累计完成的原初合金批数。
    pub primal_batches: u32,
    pub wait: Option<CatalystWait>,
}

/// 一台新单元。
pub(crate) fn new_unit(tier: u8) -> CatalystUnit {
    let port = Port {
        node: 0,
        tier,
        width: 1,
        seq: 0,
    };
    CatalystUnit::new(port, Forge::new(1, 0, 0, TANK_ML), CATALYST_POWER)
}

impl Row {
    /// 按炉体大小和线圈档位定同时开几批（汇聚拉满时再翻倍）、每批多少功率（暂定，待平衡）。
    pub fn set_body(&mut self, giant: bool) {
        let (batches, power) = match (giant, self.coil) {
            (false, _) => (1, CATALYST_POWER),
            (true, ..=6) => (8, GIANT_POWER),
            (true, _) => (32, GIANT_POWER),
        };
        self.unit.set_scale(batches, power);
    }

    pub fn new(tier: u8) -> Self {
        Self {
            unit: new_unit(tier),
            hatches: Default::default(),
            index: None,
            port: None,
            settled: 0,
            owed: 0,
            smelt: PLAIN,
            installed_regen: 0,
            coil: 6,
            primal_batches: 0,
            wait: None,
        }
    }

    /// 把单元走到 `now`，搬出产物与残液，空闲且备齐时开下一批。
    pub fn service(&mut self, now: u64, ids: &CatalystIds) {
        self.unit.step(now, &[]);
        let done = self.unit.forge().done;
        if let Some(smelt) = ids.get(self.smelt) {
            let delta = done - self.settled;
            let (item, count) = smelt.output;
            if CATALYST_SMELTS[self.smelt as usize].output.0 == "primal_alloy_ingot" {
                self.primal_batches = self.primal_batches.saturating_add(delta);
            }
            self.owed += delta * count;
            self.settled = done;
            if self.owed > 0 {
                let owed = self.owed;
                let put = self.hatches[ITEM_OUT].with(|m| m.output.insert(item, owed));
                self.owed -= put.unwrap_or(0);
            }
            // 装了炉内再生槽时残液优先留在炉内就地还原为催化液，仅在接近槽容上限时才向出口泄放。
            let forge = self.unit.forge();
            let drain_ml = if forge.regen_units > 0 {
                let keep = forge.residue_cap_ml.saturating_sub(1_000);
                forge.residue_ml.saturating_sub(keep)
            } else {
                forge.residue_ml
            };
            if drain_ml > 0 {
                let moved = self.hatches[RESIDUE_OUT].pour(smelt.residue, drain_ml);
                self.unit.take_residue(moved);
            }
        }
        self.wait = None;
        // 大炉一次做许多批，汇聚度拉满时再翻倍，有空位就接着备料。
        while self.unit.forge().in_flight() < self.slots() {
            self.wait = self.feed(ids);
            if self.wait.is_some() {
                break;
            }
        }
    }

    fn slots(&self) -> usize {
        self.unit.slots(self.port.map_or(0, |p| p.capacity()))
    }

    /// 料口里够哪种就炼哪种；炉里、出口都清空了才换。
    fn pick(&mut self, ids: &CatalystIds) {
        let busy = self.unit.forge().in_flight() > 0 || self.unit.forge().residue_ml > 0;
        if busy || self.owed > 0 {
            return;
        }
        let coil = self.coil;
        let ready = (0..CATALYST_SMELTS.len() as u8)
            .find(|&i| ids.get(i).is_some_and(|s| s.coil <= coil && self.holds(s)));
        self.smelt = ready.unwrap_or(PLAIN);
        self.refresh_regen();
    }

    // 中毒残液只能经过外置排放阀。换料或读档后按当前炼法恢复炉内再生能力。
    pub fn refresh_regen(&mut self) {
        let poisoned = CATALYST_SMELTS
            .get(self.smelt as usize)
            .is_some_and(|s| s.fluids[1] == "poisoned_catalyst_t7");
        let count = if poisoned { 0 } else { self.installed_regen };
        self.unit.set_regen_units(count);
    }

    fn holds(&self, s: &Resolved) -> bool {
        let held =
            self.hatches[ITEM_IN].with(|m| s.inputs.iter().all(|&(i, n)| m.input.count(i) >= n));
        held == Some(true)
    }

    /// 备料开工；开不了时返回缺口，一样料都不扣。
    fn feed(&mut self, ids: &CatalystIds) -> Option<CatalystWait> {
        self.pick(ids);
        let smelt = ids.get(self.smelt)?;
        if self.owed > 0 {
            return Some(CatalystWait::OutputFull);
        }
        // 拆低了线圈就不再开这种。
        if smelt.coil > self.coil || !self.holds(smelt) {
            return Some(CatalystWait::Items);
        }
        let (fluid, residue) = (smelt.fluid, smelt.residue);
        let (cost, made) = self.unit.next_batch_ml();
        // 一批不超过 1,000 毫升；优先复用炉内再生出的催化液，不足部分再从液口补足。
        let cost = cost as u32;
        let internal = self.unit.forge().catalyst_ml.min(u64::from(cost)) as u32;
        let need_ext = cost - internal;
        if need_ext > 0 && !self.hatches[FLUID_IN].holds_batch(fluid, need_ext) {
            return Some(CatalystWait::Catalyst);
        }
        let room = self.hatches[RESIDUE_OUT].with(|m| {
            m.tanks_out
                .iter()
                .map(|t| {
                    let t = t.read().unwrap_or_else(|e| e.into_inner());
                    let ours = t.contents().is_none_or(|(f, _)| f == residue);
                    if ours {
                        u64::from(t.space())
                    } else {
                        0
                    }
                })
                .sum::<u64>()
        });
        let forge = self.unit.forge();
        let batches = forge.in_flight() as u64 + 1;
        // 出口一次装不下的那部分先留在大炉自己的槽里；装了炉内再生槽时优先在炉内留槽循环。
        let inside = if forge.regen_units > 0 {
            forge.residue_cap_ml.saturating_sub(1_000)
        } else {
            forge.residue_cap_ml - TANK_ML
        };
        if forge.residue_ml > inside
            || room.unwrap_or(0) + inside < forge.residue_ml + made * batches
        {
            return Some(CatalystWait::ResidueFull);
        }
        self.hatches[ITEM_IN].with(|m| {
            for &(i, n) in &smelt.inputs {
                m.input.extract(i, n);
            }
        });
        if need_ext > 0 {
            let drawn = self.hatches[FLUID_IN].draw_batches(fluid, need_ext, 1);
            self.unit.add_catalyst(u64::from(drawn * need_ext));
        }
        self.unit.order(1);
        None
    }
}
