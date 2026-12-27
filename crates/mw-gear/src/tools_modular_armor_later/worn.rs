//! 穿在身上的模块护甲：一件护甲上已装了哪些部件、还能装什么、合起来的防护数值。
//!
//! 部件按物品名记（不带 `base:` 前缀），接线方把名单原样存进物品附加数据。
//! 四种甲片各有取舍：皮轻（加移速），青铜抗击退，钢最硬，钛略软但不拖慢脚步。

use super::{ArmorMod, ArmorSlot, Fastener, Lining, PlateMaterial, MOD_SLOTS};

/// 护甲胚的物品名，如 `armor_head`；不是护甲胚返回 `None`。
pub fn frame_slot(item: &str) -> Option<ArmorSlot> {
    let slot = short(item).strip_prefix("armor_")?;
    ArmorSlot::ALL.into_iter().find(|s| s.key() == slot)
}

fn short(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 一件护甲胚上已装的部件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worn {
    /// 部位。
    pub slot: ArmorSlot,
    /// 甲片材料。
    pub plate: Option<PlateMaterial>,
    /// 衬里。
    pub lining: Option<Lining>,
    /// 扣件。
    pub fastener: Option<Fastener>,
    /// 改装件。
    pub mods: Vec<ArmorMod>,
}

/// 装齐甲片、衬里、扣件后的数值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guard {
    /// 护甲值。
    pub defense: u32,
    /// 护甲韧性。
    pub toughness: u32,
    /// 击退抗性（千分比）。
    pub knockback_permille: u16,
    /// 耐久上限。
    pub durability: u32,
    /// 移速加成（百分比）。
    pub speed_pct: u32,
}

impl Worn {
    /// 空护甲胚。
    pub fn empty(slot: ArmorSlot) -> Self {
        Self {
            slot,
            plate: None,
            lining: None,
            fastener: None,
            mods: Vec::new(),
        }
    }

    /// 由部件名单还原；认不出或装不下的名字忽略。
    pub fn from_parts<'a>(slot: ArmorSlot, parts: impl IntoIterator<Item = &'a str>) -> Self {
        let mut worn = Self::empty(slot);
        for part in parts {
            worn.install(part, u32::MAX);
        }
        worn
    }

    /// 手里有 `have` 件 `item` 时装一次：装上返回消耗件数，装不了返回 `None`。
    pub fn install(&mut self, item: &str, have: u32) -> Option<u32> {
        let item = short(item);
        if let Some(plate) = self.plate_named(item) {
            let need = self.slot.plate_count();
            if self.plate.is_some() || have < need {
                return None;
            }
            self.plate = Some(plate);
            return Some(need);
        }
        if have == 0 {
            return None;
        }
        if let Some(key) = item.strip_prefix("lining_") {
            let lining = Lining::ALL.into_iter().find(|l| l.key() == key)?;
            if self.lining.is_some() {
                return None;
            }
            self.lining = Some(lining);
        } else if let Some(key) = item.strip_prefix("fastener_") {
            let fastener = Fastener::ALL.into_iter().find(|f| f.key() == key)?;
            if self.fastener.is_some() {
                return None;
            }
            self.fastener = Some(fastener);
        } else {
            let m = MODS.into_iter().find(|m| short(m.id()) == item)?;
            let fits = m.only_slot().is_none_or(|s| s == self.slot);
            if !fits || self.mods.len() >= MOD_SLOTS || self.mods.contains(&m) {
                return None;
            }
            self.mods.push(m);
        }
        Some(1)
    }

    fn plate_named(&self, item: &str) -> Option<PlateMaterial> {
        PlateMaterial::ALL
            .into_iter()
            .find(|p| short(&p.plate_id(self.slot)) == item)
    }

    /// 甲片、衬里、扣件都装齐时的数值。
    pub fn guard(&self) -> Option<Guard> {
        let (plate, lining, fastener) = (self.plate?, self.lining?, self.fastener?);
        let i = self.slot as usize;
        let (defense, mut toughness, mut knockback, speed_pct) = match plate {
            PlateMaterial::Leather => ([1, 3, 2, 1][i], 0, 0, 3),
            PlateMaterial::Bronze => ([2, 5, 4, 2][i], 0, 80, 0),
            PlateMaterial::Steel => ([3, 8, 6, 3][i], 2, 0, 0),
            PlateMaterial::Titanium => ([3, 7, 5, 3][i], 1, 0, 2),
        };
        let mut durability = lining.durability();
        match fastener {
            Fastener::Plain => {}
            Fastener::Bronze => knockback += 50,
            Fastener::Steel => toughness += 1,
            Fastener::Titanium => durability += durability / 4,
        }
        Some(Guard {
            defense,
            toughness,
            knockback_permille: knockback,
            durability,
            speed_pct,
        })
    }

    /// 已装部件的物品名，按甲片、衬里、扣件、改装件排列。
    pub fn parts(&self) -> Vec<String> {
        let plate = self.plate.map(|p| p.plate_id(self.slot));
        let lining = self.lining.map(|l| format!("lining_{}", l.key()));
        let fastener = self.fastener.map(|f| format!("fastener_{}", f.key()));
        let mods = self.mods.iter().map(|m| m.id().to_owned());
        plate
            .into_iter()
            .chain(lining)
            .chain(fastener)
            .chain(mods)
            .map(|k| short(&k).to_owned())
            .collect()
    }
}

/// 全部改装件。
const MODS: [ArmorMod; 4] = [
    ArmorMod::Step,
    ArmorMod::Fireproof,
    ArmorMod::Featherfall,
    ArmorMod::Breath,
];
