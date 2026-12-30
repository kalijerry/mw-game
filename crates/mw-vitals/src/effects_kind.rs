//! 全部基础状态效果种类枚举。

mod codec;

/// 支持的基础状态效果种类（覆盖 40 种纯底座生存/战斗/探险/环境效果）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StatusKind {
    /// 防火：免疫火焰与熔岩伤害。
    FireResist,
    /// 再生：按周期恢复生命。
    Regeneration,
    /// 夜视：提升暗处可见度。
    NightVision,
    /// 中毒：按周期造成持续伤害（保留至少 1 点生命）。
    Poison,
    /// 力量：提升近战攻击伤害。
    Strength,
    /// 缓降：减缓下落并免除跌落伤害。
    SlowFalling,
    /// 迅捷：提升移动速度。
    Speed,
    /// 水下呼吸：水下不消耗氧气。
    WaterBreathing,
    /// 缓慢：降低移动速度。
    Slowness,
    /// 急迫：加快挖掘与挥击速度。
    Haste,
    /// 挖掘疲劳：降低挖掘与挥击速度。
    MiningFatigue,
    /// 瞬间治疗：立即回复生命。
    InstantHealth,
    /// 瞬间伤害：立即造成伤害。
    InstantDamage,
    /// 跳跃提升：提高跳跃高度并减轻摔落伤害。
    JumpBoost,
    /// 反胃：造成画面摇晃畸变。
    Nausea,
    /// 抗性提升：按比例减免所受伤害。
    Resistance,
    /// 隐身：隐藏身影并降低被察觉距离。
    Invisibility,
    /// 失明：大幅缩短视野并限制疾跑。
    Blindness,
    /// 黑暗：周期性压暗周围光照视野。
    Darkness,
    /// 饥饿：持续加速饱食消耗。
    Hunger,
    /// 虚弱：降低近战攻击伤害。
    Weakness,
    /// 凋蚀：按周期造成可致死的暗蚀伤害。
    Wither,
    /// 生命提升：临时提高生命值上限。
    HealthBoost,
    /// 伤害吸收：提供临时吸收护盾值。
    Absorption,
    /// 饱和：持续回复饱食度与饱和度。
    Saturation,
    /// 发光：轮廓高亮显示，便于辨识位置。
    Glowing,
    /// 飘浮：使实体持续向上漂浮。
    Levitation,
    /// 幸运：提升战利品与垂钓收获品质。
    Luck,
    /// 霉运：降低战利品与垂钓收获品质。
    Unluck,
    /// 潮涌能量：水下同时提供夜视、呼吸与挖掘加成。
    ConduitPower,
    /// 海豚助泳：显著提升水中游动速度。
    DolphinsGrace,
    /// 不祥预兆：触发村落或试炼事件的先兆。
    BadOmen,
    /// 劫掠预兆：倒计时结束触发劫掠波次。
    RaidOmen,
    /// 试炼预兆：触发高强度试炼挑战。
    TrialOmen,
    /// 村落英雄：提升与村落居民交易的优惠。
    HeroOfVillage,
    /// 风能：倒下时释放气流冲击。
    WindCharged,
    /// 蛛网：倒下时在周围生成滞留蛛网。
    Weaving,
    /// 渗液：倒下时生成小型凝胶生物。
    Oozing,
    /// 虫蚀：受伤时概率钻出小型蠹虫。
    Infested,
    /// 霜冻：触发寒颤摇晃与周期性寒伤，对接霜冻药水与冰球。
    Frostbite,
}

impl StatusKind {
    /// 全部状态效果的固定枚举顺序。
    pub const ALL: [Self; 40] = [
        Self::FireResist,
        Self::Regeneration,
        Self::NightVision,
        Self::Poison,
        Self::Strength,
        Self::SlowFalling,
        Self::Speed,
        Self::WaterBreathing,
        Self::Slowness,
        Self::Haste,
        Self::MiningFatigue,
        Self::InstantHealth,
        Self::InstantDamage,
        Self::JumpBoost,
        Self::Nausea,
        Self::Resistance,
        Self::Invisibility,
        Self::Blindness,
        Self::Darkness,
        Self::Hunger,
        Self::Weakness,
        Self::Wither,
        Self::HealthBoost,
        Self::Absorption,
        Self::Saturation,
        Self::Glowing,
        Self::Levitation,
        Self::Luck,
        Self::Unluck,
        Self::ConduitPower,
        Self::DolphinsGrace,
        Self::BadOmen,
        Self::RaidOmen,
        Self::TrialOmen,
        Self::HeroOfVillage,
        Self::WindCharged,
        Self::Weaving,
        Self::Oozing,
        Self::Infested,
        Self::Frostbite,
    ];

    /// 是否属于负面效果。
    pub const fn is_negative(self) -> bool {
        matches!(
            self,
            Self::Poison
                | Self::Slowness
                | Self::MiningFatigue
                | Self::InstantDamage
                | Self::Nausea
                | Self::Blindness
                | Self::Darkness
                | Self::Hunger
                | Self::Weakness
                | Self::Wither
                | Self::Levitation
                | Self::Unluck
                | Self::BadOmen
                | Self::RaidOmen
                | Self::TrialOmen
                | Self::WindCharged
                | Self::Weaving
                | Self::Oozing
                | Self::Infested
                | Self::Frostbite
        )
    }

    /// 是否为瞬间结算型效果（不占用持续倒计时槽）。
    pub const fn is_instant(self) -> bool {
        matches!(self, Self::InstantHealth | Self::InstantDamage)
    }
}
