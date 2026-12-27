//! 能拿在手里干活的鹤嘴锄与重劈刀：工具胚装一块刃部，再装一个扣件当箍件。
//!
//! 刃部决定挖掘等级、速度、耐久和劈砍伤害，扣件只加耐久。装齐刃部才能用，部件装上后不拆。
//! 部件按物品名记（不带 `base:` 前缀）。数值是暂定值。

use super::LaterShape;

/// 一种刃材的数值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blade {
    /// 材料键名。
    pub material: &'static str,
    /// 挖掘等级。
    pub tier: u8,
    /// 挖掘速度（百分比）。
    pub speed_pct: u16,
    /// 耐久上限。
    pub durability: u32,
    /// 重劈刀的单下伤害。
    pub damage: u32,
}

const fn blade(
    material: &'static str,
    tier: u8,
    speed_pct: u16,
    durability: u32,
    damage: u32,
) -> Blade {
    Blade {
        material,
        tier,
        speed_pct,
        durability,
        damage,
    }
}

/// 九种刃材。燧石快而脆，镍钢比钢慢但经用，钨比钛慢但最经用。
pub const BLADES: [Blade; 9] = [
    blade("wood", 1, 200, 80, 4),
    blade("flint", 1, 300, 90, 6),
    blade("bone", 1, 250, 110, 5),
    blade("bronze", 2, 450, 300, 6),
    blade("iron", 3, 550, 350, 7),
    blade("steel", 3, 650, 600, 8),
    blade("nickel_steel", 3, 600, 850, 9),
    blade("titanium", 4, 850, 1000, 9),
    blade("tungsten", 4, 750, 1600, 10),
];

/// 扣件当箍件时加的耐久。
const BINDINGS: [(&str, u32); 4] = [
    ("plain", 20),
    ("bronze", 80),
    ("steel", 150),
    ("titanium", 250),
];

fn short(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 工具胚的形状；不是工具胚返回 `None`。
pub fn frame_shape(item: &str) -> Option<LaterShape> {
    let key = short(item).strip_prefix("tool_")?;
    LaterShape::ALL.into_iter().find(|s| s.key() == key)
}

/// 一件工具胚上已装的部件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// 形状。
    pub shape: LaterShape,
    /// 刃部。
    pub blade: Option<Blade>,
    /// 箍件的扣件材料。
    pub binding: Option<&'static str>,
}

impl Held {
    /// 空工具胚。
    pub fn empty(shape: LaterShape) -> Self {
        Self {
            shape,
            blade: None,
            binding: None,
        }
    }

    /// 由部件名单还原；认不出的名字忽略。
    pub fn from_parts<'a>(shape: LaterShape, parts: impl IntoIterator<Item = &'a str>) -> Self {
        let mut held = Self::empty(shape);
        for part in parts {
            held.install(part);
        }
        held
    }

    /// 装一件部件；形状不对或位置已占返回 `false`。
    pub fn install(&mut self, item: &str) -> bool {
        let item = short(item);
        if let Some(material) = item
            .strip_prefix("blade_")
            .and_then(|k| k.strip_prefix(self.shape.key()))
            .and_then(|k| k.strip_prefix('_'))
        {
            let found = BLADES.into_iter().find(|b| b.material == material);
            return match (self.blade, found) {
                (None, Some(b)) => {
                    self.blade = Some(b);
                    true
                }
                _ => false,
            };
        }
        let found = item
            .strip_prefix("fastener_")
            .and_then(|k| BINDINGS.iter().find(|(name, _)| *name == k));
        match (self.binding, found) {
            (None, Some((name, _))) => {
                self.binding = Some(name);
                true
            }
            _ => false,
        }
    }

    /// 装上箍件后的耐久上限；没有刃部返回 `None`。
    pub fn durability(&self) -> Option<u32> {
        let extra = BINDINGS
            .iter()
            .find(|(name, _)| Some(*name) == self.binding)
            .map_or(0, |(_, n)| *n);
        Some(self.blade?.durability + extra)
    }

    /// 当前刃部的物品名。
    pub fn blade_key(&self) -> Option<String> {
        let material = self.blade?.material;
        Some(short(&self.shape.blade_id(material)).to_owned())
    }

    /// 已装部件的物品名，刃部在前。
    pub fn parts(&self) -> Vec<String> {
        let binding = self.binding.map(|b| format!("fastener_{b}"));
        self.blade_key().into_iter().chain(binding).collect()
    }
}

/// 拿这件刃部劈砍的伤害；不是重劈刀刃部返回 `None`。
pub fn cleaver_damage(item: &str) -> Option<u32> {
    let material = short(item).strip_prefix("blade_cleaver_")?;
    BLADES
        .into_iter()
        .find(|b| b.material == material)
        .map(|b| b.damage)
}
