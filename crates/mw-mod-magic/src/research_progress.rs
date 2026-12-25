//! 谐木/谐植生长、主线里程碑与可配置稳态运转计时，接入 `magic_essence_research_later`。

use crate::tuning::{HARMONY_CROP_MS, HARMONY_SAPLING_MS, STABLE_RUN_TARGET_MS};
use mw_magic::magic_essence_research_later::{
    harvest, tree_drop, zone_grows, Event, Growth, Milestones, Seed, StableRun, STABLE_RUN_MS,
};
use mw_magic::{Essence, Zone};
use std::collections::BTreeSet;

/// 全部 7 类主线里程碑事件，顺序固定。
pub const ALL_MILESTONE_EVENTS: [Event; 7] = [
    Event::Extracted,
    Event::Infused,
    Event::WandAssembled,
    Event::NetworkOrderDone,
    Event::FieldCorePlaced,
    Event::AltarInfused,
    Event::RitualDone,
];

/// 谐木或谐植作物种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarmonyPlantKind {
    /// 谐木树苗。
    Sapling,
    /// 四基谐作物种子。
    Crop(Seed),
}

/// 一株受谐场占比控制的谐木或谐植生长状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HarmonyPlant {
    kind: HarmonyPlantKind,
    growth: Growth,
    grown_ms: u64,
    need_ms: u64,
}

impl HarmonyPlant {
    /// 新建一株谐木树苗。
    pub fn sapling() -> Self {
        Self {
            kind: HarmonyPlantKind::Sapling,
            growth: Growth::sapling(),
            grown_ms: 0,
            need_ms: HARMONY_SAPLING_MS,
        }
    }

    /// 新建一株指定基谐的谐植。
    pub fn crop(seed: Seed) -> Self {
        Self {
            kind: HarmonyPlantKind::Crop(seed),
            growth: Growth::crop(),
            grown_ms: 0,
            need_ms: HARMONY_CROP_MS,
        }
    }

    /// 按所在区当前谐场推进 `dt_ms` 毫秒，返回是否已成熟。
    pub fn step(&mut self, dt_ms: u64, zone: &Zone) -> bool {
        let ok = zone_grows(zone);
        let clamped = if ok {
            dt_ms.min(self.need_ms.saturating_sub(self.grown_ms))
        } else {
            0
        };
        if ok {
            self.grown_ms += clamped;
        }
        self.growth.step(clamped, ok)
    }

    /// 是否已成熟。
    pub fn mature(&self) -> bool {
        self.growth.mature()
    }

    /// 已累计的有效生长毫秒数。
    pub fn grown_ms(&self) -> u64 {
        self.grown_ms
    }

    /// 成熟所需的总毫秒数。
    pub fn need_ms(&self) -> u64 {
        self.need_ms
    }

    /// 作物或成树成熟时返回（谐粉份数，可选（谐质，份数））；未成熟返回 `None`。
    pub fn harvest_yield(&self) -> Option<(u32, Option<(Essence, u32)>)> {
        match self.kind {
            HarmonyPlantKind::Sapling => {
                let dust = tree_drop(&self.growth);
                (dust > 0).then_some((dust, None))
            }
            HarmonyPlantKind::Crop(seed) => {
                harvest(&self.growth, seed).map(|(dust, e, n)| (dust, Some((e, n))))
            }
        }
    }
}

/// 团队里程碑记录器，对每个事件仅在首次触发时计数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MilestoneTracker {
    inner: Milestones,
    done: BTreeSet<&'static str>,
}

impl MilestoneTracker {
    /// 记录一次主线事件；首次达成返回里程碑标识，重复返回 `None`。
    pub fn record(&mut self, event: Event) -> Option<&'static str> {
        let id = self.inner.record(event)?;
        self.done.insert(id);
        Some(id)
    }

    /// 指定里程碑是否已达成。
    pub fn has(&self, id: &str) -> bool {
        self.inner.has(id)
    }

    /// 已达成的里程碑数量。
    pub fn count(&self) -> usize {
        self.done.len()
    }

    /// 是否已达成全部 7 类主线里程碑。
    pub fn all_done(&self) -> bool {
        self.done.len() == ALL_MILESTONE_EVENTS.len()
    }
}

/// 稳态运转计时器：支持可配置的目标时长，默认取 `tuning::STABLE_RUN_TARGET_MS`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StableRunTracker {
    target_ms: u64,
    run_ms: u64,
    reached: bool,
    inner: StableRun,
}

impl Default for StableRunTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl StableRunTracker {
    /// 使用 `tuning::STABLE_RUN_TARGET_MS` 构造默认计时器。
    pub fn new() -> Self {
        Self {
            target_ms: STABLE_RUN_TARGET_MS,
            run_ms: 0,
            reached: false,
            inner: StableRun::default(),
        }
    }

    /// 以指定目标时长构造计时器（必须大于 0）。
    pub fn with_target(target_ms: u64) -> Result<Self, String> {
        if target_ms == 0 {
            return Err("稳态运转目标时长必须大于 0".into());
        }
        Ok(Self {
            target_ms,
            run_ms: 0,
            reached: false,
            inner: StableRun::default(),
        })
    }

    /// 推进 `dt_ms` 毫秒；有失稳计数时清零当前连续时长但保留已达成标记。
    /// 首次达标返回 `true`，之后不再重复触发。
    pub fn step(&mut self, dt_ms: u64, instability: u32) -> bool {
        let clamped = if instability > 0 {
            0
        } else {
            dt_ms.min(self.target_ms.saturating_sub(self.run_ms))
        };
        if self.target_ms == STABLE_RUN_MS {
            let first = self.inner.step(clamped, instability);
            self.run_ms = self.inner.run_ms();
            self.reached |= first;
            return first;
        }
        if instability > 0 {
            self.run_ms = 0;
            return false;
        }
        self.run_ms += clamped;
        let first = self.run_ms >= self.target_ms && !self.reached;
        self.reached |= first;
        first
    }

    /// 当前已连续无失稳的毫秒数。
    pub fn run_ms(&self) -> u64 {
        self.run_ms
    }

    /// 稳态运转目标时长（毫秒）。
    pub fn target_ms(&self) -> u64 {
        self.target_ms
    }

    /// 是否已达成过稳态运转里程碑。
    pub fn reached(&self) -> bool {
        self.reached
    }

    /// 编码为定长版本化字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(18);
        out.push(1);
        out.extend(self.target_ms.to_le_bytes());
        out.extend(self.run_ms.to_le_bytes());
        out.push(u8::from(self.reached));
        out
    }

    /// 解码并校验目标时长、进度边界与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "稳态运转计时存档无效";
        let [1, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let (target_b, rest) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let (run_b, tail) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let &[reached_b @ (0 | 1)] = tail else {
            return Err(BAD.into());
        };
        let target_ms = u64::from_le_bytes(*target_b);
        let run_ms = u64::from_le_bytes(*run_b);
        let reached = reached_b == 1;
        if target_ms == 0 || run_ms > target_ms || (!reached && run_ms == target_ms) {
            return Err(BAD.into());
        }
        let mut inner = StableRun::default();
        if target_ms == STABLE_RUN_MS {
            if reached {
                inner.step(STABLE_RUN_MS, 0);
                if run_ms < STABLE_RUN_MS {
                    inner.step(0, 1);
                    if run_ms > 0 {
                        inner.step(run_ms, 0);
                    }
                }
            } else if run_ms > 0 {
                inner.step(run_ms, 0);
            }
        }
        Ok(Self {
            target_ms,
            run_ms,
            reached,
            inner,
        })
    }
}
