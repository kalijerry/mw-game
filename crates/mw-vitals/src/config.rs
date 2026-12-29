//! 全部数值。生命以点计，时间以毫秒计。

#[derive(Clone, Debug, PartialEq)]
pub struct VitalsConfig {
    pub max_health: u32,
    /// 水下能憋气的毫秒数。
    pub max_air_ms: u32,
    /// 回到水面后氧气恢复得比消耗快几倍。
    pub air_refill: u32,
    pub drown_interval_ms: u32,
    pub drown_damage: u32,
    pub lava_interval_ms: u32,
    pub lava_damage: u32,
    /// 离开熔岩后还会烧多久。
    pub burn_ms: u32,
    pub burn_interval_ms: u32,
    pub burn_damage: u32,
    pub suffocate_interval_ms: u32,
    pub suffocate_damage: u32,
    pub void_interval_ms: u32,
    pub void_damage: u32,
    /// 受伤后的无敌时间，期间的非命令伤害无效。
    pub invuln_ms: u32,
    /// 刚重生的无敌时间，够从守在重生点的敌怪中间跑开。
    pub respawn_invuln_ms: u32,
    /// 摔落不受伤的最大高度，方块。
    pub safe_fall: f32,
    /// 受伤后多久开始自然回复。
    pub regen_delay_ms: u32,
    /// 满饱食且有饱和度时快速自然回复每 1 点的间隔。
    pub fast_regen_interval_ms: u32,
    /// 常规自然回复每 1 点的间隔。
    pub regen_interval_ms: u32,
    /// 饱食归零后饥饿扣血的间隔。
    pub starve_interval_ms: u32,
    /// 每次饥饿扣血的点数。
    pub starve_damage: u32,
    /// 饥饿扣血保留的最低生命值（默认 1 不致死，设为 0 可饿死）。
    pub starve_floor: u32,
    /// 细雪或严寒中蓄满冻伤计量槽所需的游戏毫秒。
    pub freeze_full_ms: u32,
    /// 离开细雪后每毫秒解冻的倍率。
    pub freeze_thaw_rate: u32,
    /// 着火或浸在熔岩中每毫秒快速解冻的倍率。
    pub freeze_fire_thaw_rate: u32,
    /// 蓄满冻伤槽后每次受冻伤的间隔（毫秒）。
    pub freeze_interval_ms: u32,
    /// 基础单次冻伤点数（再乘怕冷/耐寒倍率）。
    pub freeze_damage: u32,
    /// 环境伤害能否致死；为假时最多降到 1 点。
    pub env_can_kill: bool,
}

impl Default for VitalsConfig {
    fn default() -> Self {
        Self {
            max_health: 20,
            max_air_ms: 15_000,
            air_refill: 4,
            drown_interval_ms: 1_000,
            drown_damage: 2,
            lava_interval_ms: 500,
            lava_damage: 4,
            burn_ms: 8_000,
            burn_interval_ms: 1_000,
            burn_damage: 1,
            suffocate_interval_ms: 500,
            suffocate_damage: 1,
            void_interval_ms: 500,
            void_damage: 4,
            invuln_ms: 500,
            respawn_invuln_ms: 5_000,
            safe_fall: 3.0,
            regen_delay_ms: 4_000,
            fast_regen_interval_ms: 500,
            regen_interval_ms: 4_000,
            starve_interval_ms: 4_000,
            starve_damage: 1,
            starve_floor: 1,
            freeze_full_ms: 7_000,
            freeze_thaw_rate: 2,
            freeze_fire_thaw_rate: 6,
            freeze_interval_ms: 2_000,
            freeze_damage: 1,
            env_can_kill: true,
        }
    }
}
