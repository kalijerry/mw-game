//! 露天单格农田的土壤、环境、事件与生长状态模拟。
//!
//! 按确定性游戏毫秒推进生长与收获，只在输入变化前用旧值结算到变化时刻。

use crate::growth::{Growth, Phase};
use crate::{nutrient_per_stage, CropDef, CropTable, Traits};
use mw_genome::{Climate, EnvMiss};
mod advance_with_rain;

/// 单格农田的土壤养分状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Soil {
    /// 当前土壤养分（0–100）。
    pub nutrient: u32,
}
impl Soil {
    /// 施用 1/4 份肥料，增加 25 点养分，上限 100。
    pub fn feed_quarter(&mut self) {
        self.nutrient = self.nutrient.saturating_add(25).min(100);
    }
    /// 养分低于 25 且微份肥料至少 30 时自动扣除 30 微份并补充 25 点养分，成功返回 `true`。
    pub fn tend(&mut self, fert_micro: &mut u32) -> bool {
        if self.nutrient >= 25 || *fert_micro < 30 {
            return false;
        }
        *fert_micro -= 30;
        self.feed_quarter();
        true
    }
}

/// 单格农田的环境快照。
pub struct PlotEnv<'a> {
    /// 当前温湿度。
    pub climate: Climate,
    /// 当前是否湿润或已灌溉。
    pub watered: bool,
    /// 作物正下方第二格的基质方块标识（若有）。
    pub below2: Option<&'a str>,
}
/// 露天农田无法开长或继续推进的阻塞原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// 首阶段缺少指定的基质方块。
    Substrate(String),
    /// 温湿度超出作物耐受窗口。
    Climate(Vec<EnvMiss>),
    /// 缺水或未湿润。
    Dry,
    /// 养分不足以启动当前阶段。
    Nutrient {
        /// 本阶段所需养分。
        need: u32,
        /// 当前土壤养分。
        have: u32,
    },
    /// 光照不足。
    Dark,
}
/// 露天农田推进或收获产生的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlotEvent {
    /// 收获事件。
    Harvest {
        /// 收获发生的游戏毫秒时刻。
        at_ms: u64,
        /// 实际产出件数。
        items: u32,
        /// 因上限被丢弃的件数。
        discarded: u64,
    },
    /// 阻塞状态变更事件。
    Blocked {
        /// 阻塞发生的游戏毫秒时刻。
        at_ms: u64,
        /// 阻塞原因。
        why: Block,
    },
}
/// 地块对外展示的当前状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlotState {
    /// 处于生长或待重试状态。
    Growing {
        /// 当前阶段编号（从 1 开始）。
        stage: u8,
        /// 当前阶段到期或下次待检查的游戏毫秒时刻。
        due_ms: u64,
    },
    /// 已成熟等待收获。
    Mature,
    /// 因环境或养分缺口而阻塞。
    Blocked(Block),
}
/// 单格露天农田的作物生长状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plot {
    pub(crate) growth: Growth,
    pub(crate) blocked: Option<Block>,
}

impl Plot {
    /// 在 `now_ms` 时刻于该地块种下指定作物与性状。
    pub fn plant(crop: u16, traits: Traits, now_ms: u64) -> Self {
        Self {
            growth: Growth::new(crop, traits, now_ms),
            blocked: None,
        }
    }
    /// 返回地块当前对外状态（阻塞优先于成熟与生长）。
    pub fn state(&self) -> PlotState {
        if let Some(why) = &self.blocked {
            return PlotState::Blocked(why.clone());
        }
        if self.growth.phase == Phase::Ripe {
            return PlotState::Mature;
        }
        PlotState::Growing {
            stage: self.growth.stage,
            due_ms: self.growth.at,
        }
    }
    /// 最近已经开始的生长阶段。下一阶段因缺水等原因尚未开始时仍显示上一阶段。
    pub fn started_stage(&self) -> u8 {
        self.growth
            .stage
            .saturating_sub(u8::from(self.blocked.is_some()))
            .max(1)
    }

    /// 作物在表中的编号。
    pub fn crop(&self) -> u16 {
        self.growth.crop
    }
    /// 种下时的性状。
    pub fn traits(&self) -> Traits {
        self.growth.traits
    }

    /// 返回当前作物的产率余数。
    pub fn remainder(&self) -> u32 {
        self.growth.acc.rem
    }

    fn start_with(
        &mut self,
        at: u64,
        def: &CropDef,
        soil: &mut Soil,
        env: &PlotEnv,
        lit: bool,
        pacing: impl FnOnce(u8, u64) -> u32,
    ) -> Result<(), Block> {
        if !lit {
            return Err(Block::Dark);
        }
        let g = &mut self.growth;
        if g.stage == 1 {
            if let Some(id) = &def.substrate {
                if env.below2 != Some(id.as_str()) {
                    return Err(Block::Substrate(id.clone()));
                }
            }
        }
        g.climate(def, env.climate).map_err(Block::Climate)?;
        if !env.watered {
            return Err(Block::Dry);
        }
        let need = nutrient_per_stage(g.traits.growth);
        if soil.nutrient < need {
            return Err(Block::Nutrient {
                need,
                have: soil.nutrient,
            });
        }
        let pct = pacing(g.stage, at);
        soil.nutrient -= need;
        g.begin(def, at, pct);
        self.blocked = None;
        Ok(())
    }

    fn reap(&mut self, def: &CropDef, at_ms: u64) -> PlotEvent {
        let payout = self.growth.reap(def, 1);
        PlotEvent::Harvest {
            at_ms,
            items: payout.items,
            discarded: payout.discarded,
        }
    }

    /// 冻结时把当前生长或重试时刻后移 `dt_ms`，不推进阶段也不丢剩余进度。
    pub fn defer_by(&mut self, dt_ms: u64) {
        if dt_ms > 0 && !matches!(self.growth.phase, Phase::Ripe | Phase::Beyond) {
            self.growth.at = self.growth.at.saturating_add(dt_ms);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_to(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv,
        lit: bool,
        auto_harvest: bool,
        mut pacing: impl FnMut(u8, u64) -> u32,
    ) -> Vec<PlotEvent> {
        let mut events = Vec::new();
        let def = &t.defs[self.growth.crop as usize];
        while self.growth.at <= now_ms && self.growth.phase != Phase::Beyond {
            let retry = self.blocked.is_some() || self.growth.phase == Phase::Ripe;
            let at_ms = if retry { now_ms } else { self.growth.at };
            self.growth.complete(def);
            if self.growth.phase == Phase::Ripe {
                if !auto_harvest {
                    break;
                }
                events.push(self.reap(def, at_ms));
            }
            if let Err(why) = self.start_with(at_ms, def, soil, env, lit, &mut pacing) {
                if self.blocked.as_ref() != Some(&why) {
                    events.push(PlotEvent::Blocked {
                        at_ms,
                        why: why.clone(),
                    });
                    self.growth.at = at_ms;
                    self.blocked = Some(why);
                }
                break;
            }
        }
        events
    }

    /// 在默认光照充足且环境恒定条件下推进地块至 `now_ms`，`auto_harvest` 控制成熟后是否自动收获并续长。
    pub fn advance_to(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv,
        pacing_percent: u32,
        auto_harvest: bool,
    ) -> Vec<PlotEvent> {
        self.step_to(now_ms, t, soil, env, true, auto_harvest, |_, _| {
            pacing_percent
        })
    }
}
