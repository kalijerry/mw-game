//! 宿主与生命状态之间交换的小类型。

use crate::{DamageSource, VitalsConfig};

/// 实体的冷热敏感度（决定冻伤倍率）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColdSensitivity {
    /// 普通生物/玩家：1× 冻伤。
    #[default]
    Normal,
    /// 怕冷生物：5× 冻伤。
    Sensitive,
    /// 耐寒生物：0× 冻伤且不累积冻伤。
    Resistant,
}

impl ColdSensitivity {
    /// 对应的整数冻伤倍率。
    pub const fn damage_mul(self) -> u32 {
        match self {
            Self::Normal => 1,
            Self::Sensitive => 5,
            Self::Resistant => 0,
        }
    }
}

/// 判断物品键是否属于可免疫冻伤的轻皮甲部件。
pub fn is_light_leather_armor(item_key: &str) -> bool {
    let short = item_key.strip_prefix("base:").unwrap_or(item_key);
    matches!(
        short,
        "leather_helmet"
            | "leather_cap"
            | "leather_chestplate"
            | "leather_tunic"
            | "leather_leggings"
            | "leather_pants"
            | "leather_boots"
            | "light_leather_helmet"
            | "light_leather_chestplate"
            | "light_leather_leggings"
            | "light_leather_boots"
            | "light_boots"
    )
}

/// 判断物品键是否为可站在细雪并攀降的轻靴。
pub fn is_light_leather_boots(item_key: &str) -> bool {
    let short = item_key.strip_prefix("base:").unwrap_or(item_key);
    matches!(
        short,
        "leather_boots" | "light_leather_boots" | "light_boots"
    )
}

/// 玩家此刻周围的情况，由宿主按世界判断后填入。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// 身体泡在熔岩里。
    pub in_lava: bool,
    /// 身体泡在水里（能灭火）。
    pub in_water: bool,
    /// 头泡在水里（消耗氧气）。
    pub head_in_water: bool,
    /// 头卡在实心方块里。
    pub head_in_solid: bool,
    /// 掉到了世界底部以下。
    pub below_void: bool,
    /// 允许自然回复。饱腹低于 18 时宿主传假。
    pub regen: bool,
    /// 满饱食且有饱和度，启用快速自然回复。
    pub fast_regen: bool,
    /// 自然回复加快的百分比（菜肴增益），`0` 表示不加快。
    pub regen_percent: u32,
    /// 饱食度归零，周期性触发饥饿扣血。
    pub starving: bool,
    /// 可选憋气上限覆写（毫秒）；`0` 表示沿用 `VitalsConfig::max_air_ms`。
    pub max_air_ms: u32,
    /// 熔岩与着火伤害减免百分比（防火改装件），超过 100 按 100 算。
    pub fire_resist: u32,
    /// 身体浸在细雪中（持续累积冻伤）。
    pub in_powder_snow: bool,
    /// 穿戴轻皮甲部件等原因免疫冻伤。
    pub freeze_immune: bool,
    /// 怕冷/耐寒倍率（5× / 0×，默认 1×）。
    pub cold_sensitivity: ColdSensitivity,
}

impl Surroundings {
    /// 两次自然回复的间隔（毫秒）。
    pub fn regen_interval(&self, cfg: &VitalsConfig) -> u32 {
        let base = if self.fast_regen {
            cfg.fast_regen_interval_ms
        } else {
            cfg.regen_interval_ms
        };
        let paced = u64::from(base) * 100 / (100 + u64::from(self.regen_percent));
        paced.max(1) as u32
    }

    /// 生效的憋气上限（毫秒）。
    pub fn effective_max_air(&self, cfg: &VitalsConfig) -> u32 {
        if self.max_air_ms > 0 {
            self.max_air_ms
        } else {
            cfg.max_air_ms
        }
    }
}

/// 一次实际生效的伤害。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub source: DamageSource,
    pub amount: u32,
    /// 这一下让玩家死了。
    pub died: bool,
}

/// 摔落高度对应的伤害点数：超过安全高度的部分向上取整。
pub fn fall_damage(cfg: &VitalsConfig, fall: f32) -> u32 {
    let over = fall - cfg.safe_fall;
    if over.is_finite() && over > 0.0 {
        over.ceil() as u32
    } else {
        0
    }
}
