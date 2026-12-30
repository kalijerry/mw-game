//! 精英敌对生物生成判定、六种词缀效果与每秒回血战斗结算。

/// 精英生成概率（万分比）。
pub const ELITE_PER_MYRIAD: u32 = 200;
/// 允许生成精英的距基地最小距离（格）。
pub const ELITE_MIN_DISTANCE: u32 = 64;

/// 精英生物词缀。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affix {
    /// 坚韧：最大生命翻倍。
    Sturdy,
    /// 迅捷：移速提升至 130%。
    Swift,
    /// 重击：伤害提升至 150%。
    Heavy,
    /// 再生：每秒回复 1 点生命。
    Regen,
    /// 护卫：附带 2 名随从。
    Guard,
    /// 耐火：免疫火焰伤害。
    Fireproof,
}
impl Affix {
    /// 内容表里的标识，如 `base:affix_sturdy`。
    pub fn id(self) -> &'static str {
        match self {
            Affix::Sturdy => "base:affix_sturdy",
            Affix::Swift => "base:affix_swift",
            Affix::Heavy => "base:affix_heavy",
            Affix::Regen => "base:affix_regen",
            Affix::Guard => "base:affix_guard",
            Affix::Fireproof => "base:affix_fireproof",
        }
    }

    /// 由标识反查词缀；不认识的标识返回 `None`。
    pub fn from_id(id: &str) -> Option<Self> {
        AFFIXES.into_iter().find(|a| a.id() == id)
    }
}
pub(crate) const AFFIXES: [Affix; 6] = [
    Affix::Sturdy,
    Affix::Swift,
    Affix::Heavy,
    Affix::Regen,
    Affix::Guard,
    Affix::Fireproof,
];

/// 依据开关、距基地距离与判定值决定是否生成精英。
pub fn elite_roll(enabled: bool, dist_to_base: u32, judge: u32) -> bool {
    enabled && dist_to_base > ELITE_MIN_DISTANCE && judge < ELITE_PER_MYRIAD
}
/// 根据确定性判定值抽取 1 至 2 个互不重复的精英词缀。
pub fn pick_affixes(j_count: u32, j1: u32, j2: u32) -> Vec<Affix> {
    let first = (j1 % 6) as usize;
    let mut picks = vec![AFFIXES[first]];
    if j_count >= 5000 {
        picks.push(AFFIXES[(first + 1 + (j2 % 5) as usize) % 6]);
    }
    picks
}
/// 精英生物的词缀组合及属性加成查询。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elite {
    /// 拥有的词缀列表（1 至 2 个）。
    pub affixes: Vec<Affix>,
}
impl Elite {
    /// 按词缀计算实际最大生命值。
    pub fn max_hp(&self, base: u32) -> u32 {
        if self.affixes.contains(&Affix::Sturdy) {
            base.saturating_mul(2)
        } else {
            base
        }
    }
    /// 返回移动速度百分比（基础 100）。
    pub fn speed_percent(&self) -> u32 {
        if self.affixes.contains(&Affix::Swift) {
            130
        } else {
            100
        }
    }
    /// 返回伤害百分比（基础 100）。
    pub fn damage_percent(&self) -> u32 {
        if self.affixes.contains(&Affix::Heavy) {
            150
        } else {
            100
        }
    }
    /// 返回每秒生命回复量。
    pub fn regen_per_s(&self) -> u32 {
        u32::from(self.affixes.contains(&Affix::Regen))
    }
    /// 返回附带护卫随从的数量。
    pub fn escorts(&self) -> u32 {
        2 * u32::from(self.affixes.contains(&Affix::Guard))
    }
    /// 是否免疫火焰伤害。
    pub fn fire_immune(&self) -> bool {
        self.affixes.contains(&Affix::Fireproof)
    }
}
/// 按秒推进受击与再生的简化战斗生命状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter {
    /// 当前生命值。
    pub hp: u32,
    /// 最大生命值。
    pub max_hp: u32,
    /// 每秒回复的生命值。
    pub regen_per_s: u32,
}
impl Fighter {
    /// 结算一秒内的伤害与回复；生命归零返回 `true`。
    pub fn second(&mut self, dmg: u32) -> bool {
        self.hp = self.hp.saturating_sub(dmg);
        if self.hp == 0 {
            return true;
        }
        self.hp = self.hp.saturating_add(self.regen_per_s).min(self.max_hp);
        false
    }
}
