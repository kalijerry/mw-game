//! 核心同层符文位也能装区域装置。每轮每种装置最多处理一格。
//! 先扣生质和火把，带原方块条件写入；写失败退料，成功才出货。
use crate::life_core::{LifeCore, AROUND};
use mw_rites::magic_life_essence_altar::{orb_flow_per_s, AREA_UNLOCKS, ORBS};
use mw_runtime::sites::world_link::WorldRequest;

// 装置位顺序与 AREA_UNLOCKS 一致。
const HARVEST: u8 = 1;
const COLLECT: u8 = 2;
const IRRIGATE: u8 = 8;
const COST: u64 = 20_000;
const TORCH: &str = "base:torch_floor";
const AIR: &str = "base:air";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Setup {
    pub orb: u8,
    pub efficiency: u8,
    pub flow: u8,
    pub sealed: bool,
    pub devices: u8,
    pub torches: u8,
    pub chest: u8,
    pub irrigating: bool,
}

pub(crate) fn orb(item: &str) -> Option<u8> {
    ORBS.iter()
        .find(|r| r.0.strip_prefix("base:") == Some(item))
        .map(|r| r.1)
}
pub(crate) fn orb_name(tier: u8) -> Option<&'static str> {
    ORBS.get(usize::from(tier.checked_sub(1)?))?
        .0
        .strip_prefix("base:")
}

impl LifeCore {
    // 写方块已经预扣的量要留出退回空间，不能让相邻反应釜填掉。
    pub(crate) fn reserved(&self) -> u64 {
        self.outbox
            .pending()
            .iter()
            .filter(|r| matches!(r, WorldRequest::Write { .. }))
            .count() as u64
            * COST
    }
    pub(crate) fn capacity(&self) -> u32 {
        self.rules().cap_ml()
            + ORBS
                .iter()
                .find(|r| r.1 == self.setup.orb)
                .map_or(0, |r| r.2)
    }
    pub(crate) fn speed(&self) -> u32 {
        let base = self.rules().speed_per_s();
        if self.setup.orb > 0 {
            orb_flow_per_s(base, self.setup.flow.into())
        } else {
            base
        }
    }
    pub(crate) fn leak(&self) -> u64 {
        if self.setup.sealed || self.job.is_some() {
            return 0;
        }
        self.stored_milli
            .saturating_sub(u64::from(self.rules().cap_ml()) * 1000)
    }
    pub(crate) fn scan(&mut self, words: &[&str]) -> Result<(), String> {
        let (cells, names) = self.outbox.take_read(words)?;
        if cells.len() == 49 {
            return self.work(&names);
        }
        self.setup.chest = 0;
        self.setup.irrigating = false;
        if cells.len() != usize::from(crate::life_core::slots(self.tier))
            || self.tier < 2
            || names.iter().any(|n| n == "?")
        {
            return Ok(());
        }
        let count = |key: &str| names.iter().filter(|n| *n == key).count() as u8;
        self.runes = (
            count("base:life_altar_rune_capacity"),
            count("base:life_altar_rune_speed"),
        );
        if self.tier == 3 {
            self.setup.efficiency = count("base:life_altar_rune_efficiency");
            self.setup.flow = count("base:life_altar_rune_flow");
        }
        self.setup.sealed = count("base:life_altar_base") > 0;
        self.stored_milli = self.stored_milli.min(self.cap_milli());
        self.setup.devices = 0;
        for (i, key) in AREA_UNLOCKS.iter().enumerate() {
            if count(key) > 0 {
                self.setup.devices |= 1 << i
            }
        }
        if self.setup.devices & COLLECT != 0 {
            if let Some(i) = names.iter().position(|n| n == "base:chest") {
                self.setup.chest = (i + 1) as u8;
            }
        }
        if self.setup.torches > 0 && self.stored_milli >= COST {
            if let Some(i) = names.iter().position(|s| s == AREA_UNLOCKS[2]) {
                let [x, _, z] = AROUND[i];
                self.outbox.write([x, 1, z], TORCH, Some(AIR))?;
                self.setup.torches -= 1;
                self.stored_milli -= COST;
            }
        }
        if self.setup.devices & (HARVEST | IRRIGATE) != 0 && self.stored_milli >= COST {
            self.outbox.read(
                (-3..=3)
                    .flat_map(|z| (-3..=3).map(move |x| [x, 0, z]))
                    .collect(),
            )?;
        }
        Ok(())
    }
    fn work(&mut self, names: &[String]) -> Result<(), String> {
        if self.setup.devices & IRRIGATE != 0
            && self.stored_milli >= COST
            && names.iter().any(|n| n == "base:water")
        {
            self.setup.irrigating = true;
            self.stored_milli -= COST;
        }
        if self.setup.devices & HARVEST != 0 && self.stored_milli >= COST {
            let offsets = (-3..=3).flat_map(|z| (-3..=3).map(move |x| [x, 0, z]));
            if let Some((offset, n)) = offsets.zip(names).find(|(_, name)| produce(name).is_some())
            {
                self.outbox.write(offset, AIR, Some(n))?;
                self.stored_milli -= COST;
            }
        }
        Ok(())
    }
    pub(crate) fn collector(&self) -> Option<[mw_runtime::Coord; 3]> {
        if self.stored_milli < COST {
            return None;
        }
        let slot = self.setup.chest.checked_sub(1)?;
        Some(AROUND.get(usize::from(slot))?.map(Into::into))
    }
    pub(crate) fn collect_once(&mut self) -> Result<(), String> {
        self.collector().ok_or("没有可用的吸附装置或生质不足")?;
        self.setup.chest = 0;
        self.stored_milli -= COST;
        Ok(())
    }
    pub(crate) fn finish(&mut self, args: &[&str]) -> Result<(), String> {
        let (request, ok) = self.outbox.take_write(args)?;
        if let WorldRequest::Write { block, expect, .. } = request {
            if !ok {
                self.stored_milli = (self.stored_milli + COST).min(self.cap_milli());
                if block == TORCH {
                    self.setup.torches += 1
                }
            } else if let Some(item) = expect.as_deref().and_then(produce) {
                *self.out.entry(item).or_default() += 1;
            }
        }
        Ok(())
    }
}

// 区域种植装置与农田宿主核对过的露天作物。只认成熟外观。
fn produce(name: &str) -> Option<String> {
    let crop = name.strip_prefix("base:crop_")?.strip_suffix("_s4")?;
    if !crate::planter::PLANTER_SEEDS
        .iter()
        .any(|s| s.strip_prefix("seed_") == Some(crop))
    {
        return None;
    }
    Some(match crop {
        "berry" | "fiber" => crop.to_owned(),
        _ => format!("produce_{crop}"),
    })
}
