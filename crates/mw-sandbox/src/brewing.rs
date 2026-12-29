//! 纯底座炼药台（`base:brewing_stand`）与炼药锅（`base:cauldron`）方块登记及 5 槽酿造状态机。
//!
//! 仅依赖整数毫秒游戏时间，无线程与墙钟依赖。单机与联机权威端共用本模块规则。

use crate::brewing_recipes::{brew_step, BrewBottle};
use mw_world::{BlockId, BlockRegistry, HarvestReq, Registry, TextureLayout, ToolKind};

/// 炼药台方块名。
pub const BREWING_STAND: &str = "base:brewing_stand";
/// 炼药锅方块名。
pub const CAULDRON: &str = "base:cauldron";
/// 炼药燃料物品短键。
pub const BREW_FUEL_KEY: &str = "blaze_powder";
/// 燃料槽最大堆叠数量。
pub const MAX_FUEL_COUNT: u8 = 64;
/// 每份炽核粉提供的酿造次数。
pub const FUEL_CHARGES_PER_POWDER: u8 = 20;
/// 完成一次酿造所需的游戏毫秒（20 秒）。
pub const BREW_DURATION_MS: u32 = 20_000;

/// 在注册表末尾登记 `base:brewing_stand` 与 `base:cauldron`（跳过已登记项）。
pub fn register_brewing_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for (name, break_ms, light) in [
        (BREWING_STAND, 800u32, Some((1u8, [0xff, 0xc8, 0x64]))),
        (CAULDRON, 1_500u32, None),
    ] {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = slots.solid(name, TextureLayout::Cube)?;
        def.opaque = false;
        def.usable = true;
        def.break_ms = break_ms;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 0,
        });
        if let Some((level, color)) = light {
            (def.emission, def.emission_color) = (level, color);
        }
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}

/// 炼药台 5 槽纯确定性状态机：1 燃料槽 + 1 原料槽 + 3 药瓶槽。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrewingStand {
    /// 燃料槽中剩余炽核粉数量。
    pub fuel_count: u8,
    /// 当前已激活的燃料剩余酿造次数（0..=20）。
    pub fuel_charges: u8,
    /// 原料槽中的物品短键及数量。
    pub ingredient: Option<(String, u8)>,
    /// 三个药瓶槽内容。
    pub bottles: [Option<BrewBottle>; 3],
    /// 当前酿造进度（毫秒，0..=BREW_DURATION_MS）。
    pub progress_ms: u32,
    /// 当前是否正在酿造。
    pub active: bool,
}

impl BrewingStand {
    /// 创建空炼药台。
    pub fn new() -> Self {
        Self::default()
    }

    /// 放入炽核粉作为燃料；超过 [`MAX_FUEL_COUNT`] 时拒绝且不修改状态。
    pub fn add_fuel(&mut self, count: u8) -> bool {
        if count == 0 {
            return false;
        }
        let Some(next) = self.fuel_count.checked_add(count) else {
            return false;
        };
        if next > MAX_FUEL_COUNT {
            return false;
        }
        self.fuel_count = next;
        self.refill_charge_if_needed();
        true
    }

    fn refill_charge_if_needed(&mut self) {
        if self.fuel_charges == 0 && self.fuel_count > 0 {
            self.fuel_count -= 1;
            self.fuel_charges = FUEL_CHARGES_PER_POWDER;
        }
    }

    /// 检查当前原料与 3 个瓶槽是否至少有一个有效酿造转换。
    pub fn can_brew(&self) -> bool {
        if self.fuel_charges == 0 {
            return false;
        }
        let Some((ing, count)) = &self.ingredient else {
            return false;
        };
        if *count == 0 {
            return false;
        }
        self.bottles
            .iter()
            .flatten()
            .any(|b| brew_step(*b, ing).is_some())
    }

    /// 推进游戏时间 `dt_ms` 毫秒，返回本次完成酿造的次数（0 或多次）。
    pub fn tick(&mut self, dt_ms: u32) -> u32 {
        let mut remaining = dt_ms;
        let mut completed = 0u32;
        while remaining > 0 {
            self.refill_charge_if_needed();
            if !self.can_brew() {
                self.active = false;
                self.progress_ms = 0;
                break;
            }
            self.active = true;
            let need = BREW_DURATION_MS.saturating_sub(self.progress_ms);
            if remaining < need {
                self.progress_ms += remaining;
                break;
            }
            remaining -= need;
            self.finish_one();
            completed += 1;
        }
        completed
    }

    fn finish_one(&mut self) {
        self.progress_ms = 0;
        self.active = false;
        let Some((ing, count)) = self.ingredient.take() else {
            return;
        };
        for slot in &mut self.bottles {
            if let Some(b) = *slot {
                if let Some(next) = brew_step(b, &ing) {
                    *slot = Some(next);
                }
            }
        }
        if count > 1 {
            self.ingredient = Some((ing, count - 1));
        }
        self.fuel_charges = self.fuel_charges.saturating_sub(1);
        self.refill_charge_if_needed();
    }

    /// 按 5 个槽位的占用比例输出比较器信号 `0..=15`。
    pub fn comparator_signal(&self) -> u8 {
        let fuel_ratio = (f32::from(self.fuel_count) / 64.0).clamp(0.0, 1.0);
        let ing_ratio = self
            .ingredient
            .as_ref()
            .map_or(0.0, |(_, c)| (f32::from(*c) / 64.0).clamp(0.0, 1.0));
        let bottle_full = self.bottles.iter().filter(|b| b.is_some()).count() as f32;
        let sum = fuel_ratio + ing_ratio + bottle_full;
        if sum == 0.0 {
            0
        } else {
            (1.0 + (sum / 5.0) * 14.0).floor().clamp(1.0, 15.0) as u8
        }
    }

    /// 确定性二进制编码（用于存档）。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![
            1, // version
            self.fuel_count,
            self.fuel_charges,
            u8::from(self.active),
        ];
        out.extend_from_slice(&self.progress_ms.to_le_bytes());
        match &self.ingredient {
            Some((k, c)) => {
                let kb = k.as_bytes();
                out.push(kb.len() as u8);
                out.extend_from_slice(kb);
                out.push(*c);
            }
            None => out.push(0),
        }
        for slot in &self.bottles {
            match slot {
                Some(b) => {
                    let enc = b.encode();
                    out.push(enc.len() as u8);
                    out.extend_from_slice(&enc);
                }
                None => out.push(0),
            }
        }
        out
    }

    /// 从 [`Self::encode`] 还原状态；任何格式异常返回 `None`。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut pos = 0usize;
        let take = |pos: &mut usize, n: usize| -> Option<&[u8]> {
            let slice = bytes.get(*pos..pos.checked_add(n)?)?;
            *pos += n;
            Some(slice)
        };
        if take(&mut pos, 1)?[0] != 1 {
            return None;
        }
        let fuel_count = take(&mut pos, 1)?[0];
        let fuel_charges = take(&mut pos, 1)?[0];
        let active_byte = take(&mut pos, 1)?[0];
        if active_byte > 1 || fuel_charges > FUEL_CHARGES_PER_POWDER {
            return None;
        }
        let progress_ms = u32::from_le_bytes(take(&mut pos, 4)?.try_into().ok()?);
        if progress_ms > BREW_DURATION_MS {
            return None;
        }
        let ing_len = usize::from(take(&mut pos, 1)?[0]);
        let ingredient = if ing_len > 0 {
            let key = std::str::from_utf8(take(&mut pos, ing_len)?)
                .ok()?
                .to_owned();
            let count = take(&mut pos, 1)?[0];
            if count == 0 {
                return None;
            }
            Some((key, count))
        } else {
            None
        };
        let mut bottles = [None, None, None];
        for slot in &mut bottles {
            let len = usize::from(take(&mut pos, 1)?[0]);
            if len > 0 {
                *slot = Some(BrewBottle::decode(take(&mut pos, len)?)?);
            }
        }
        if pos != bytes.len() {
            return None;
        }
        Some(Self {
            fuel_count,
            fuel_charges,
            ingredient,
            bottles,
            progress_ms,
            active: active_byte == 1,
        })
    }
}
