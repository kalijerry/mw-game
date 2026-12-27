//! 生质祭坛核心存档层读写的全部字段，以及读档时的校验。

use crate::life_core::{slots, Job, LifeCore, LIFE_RECIPES};
use mw_runtime::sites::world_link::Outbox;
use std::collections::BTreeMap;

/// 存档层读写的全部字段。
pub(crate) struct Parts {
    pub tier: u8,
    pub setup: crate::life_area::Setup,
    pub runes: (u8, u8),
    pub stored_milli: u64,
    pub wait_ms: u64,
    pub job: Option<(u8, u64, u32)>,
    pub input: Option<(String, u32)>,
    pub out: BTreeMap<String, u32>,
    pub outbox: Outbox,
}

impl LifeCore {
    pub(crate) fn parts(&self) -> Parts {
        Parts {
            tier: self.tier,
            setup: self.setup,
            runes: self.runes,
            stored_milli: self.stored_milli,
            wait_ms: self.wait_ms,
            job: self.job.map(|j| (j.recipe as u8, j.milli, j.need)),
            input: self.input.clone(),
            out: self.out.clone(),
            outbox: self.outbox.clone(),
        }
    }

    pub(crate) fn from_parts(p: Parts) -> Result<Self, String> {
        const BAD: &str = "祭坛核心存档无效";
        if !(1..=3).contains(&p.tier)
            || p.setup.orb > 3
            || p.setup.torches > 64
            || p.setup.chest > slots(p.tier)
            || (p.setup.chest != 0 && p.setup.devices & 2 == 0)
            || (p.setup.irrigating && p.setup.devices & 8 == 0)
            || p.setup.devices > 15
            || (p.tier < 3 && (p.setup.efficiency > 0 || p.setup.flow > 0))
            || u32::from(p.setup.flow)
                + u32::from(p.setup.efficiency)
                + u32::from(p.runes.0)
                + u32::from(p.runes.1)
                > u32::from(slots(p.tier))
        {
            return Err(BAD.into());
        }
        let job = match p.job {
            None => None,
            Some((recipe, milli, cost)) => {
                let recipe = usize::from(recipe);
                let base = LIFE_RECIPES.get(recipe).ok_or(BAD)?.2;
                let need = if cost == 0 { base } else { cost };
                if !(0..=4)
                    .any(|n| mw_rites::magic_life_essence_altar::infusion_cost_ml(base, n) == need)
                {
                    return Err(BAD.into());
                }
                if milli >= u64::from(need) * 1_000 {
                    return Err(BAD.into());
                }
                Some(Job {
                    recipe,
                    milli,
                    need,
                })
            }
        };
        let core = Self {
            tier: p.tier,
            setup: p.setup,
            runes: p.runes,
            stored_milli: p.stored_milli,
            input: p.input,
            job,
            out: p.out,
            outbox: p.outbox,
            wait_ms: p.wait_ms,
        };
        if core.stored_milli > core.cap_milli().saturating_sub(core.reserved()) {
            return Err(BAD.into());
        }
        Ok(core)
    }
}
