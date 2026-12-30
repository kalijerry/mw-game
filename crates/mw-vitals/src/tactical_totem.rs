//! 不死图腾免死触发规则（纯整数、确定性，单机与独立服务端共用）。
//!
//! 只负责判断致命伤、选择消耗主手或副手图腾、计算复活生命与增益时长；
//! 不读取墙钟、不直接修改世界背包。

/// 图腾复活后保留的生命值。
pub const TOTEM_REVIVE_HP: u32 = 1;
/// 复活后再生状态持续时长（游戏毫秒，45 秒）。
pub const TOTEM_REGEN_DURATION_MS: u64 = 45_000;
/// 复活后再生状态等级。
pub const TOTEM_REGEN_AMPLIFIER: u8 = 2;
/// 复活后伤害吸收状态持续时长（游戏毫秒，5 秒）。
pub const TOTEM_ABSORPTION_DURATION_MS: u64 = 5_000;
/// 复活后伤害吸收状态等级。
pub const TOTEM_ABSORPTION_AMPLIFIER: u8 = 2;
/// 复活后防火状态持续时长（游戏毫秒，40 秒）。
pub const TOTEM_FIRE_RES_DURATION_MS: u64 = 40_000;
/// 复活后防火状态等级。
pub const TOTEM_FIRE_RES_AMPLIFIER: u8 = 1;

/// 消耗图腾的手槽。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TotemHand {
    /// 主手槽位。
    Main,
    /// 副手槽位。
    Off,
}

/// 不死图腾触发后应施加的正向增益。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TotemBuffSpec {
    /// 状态标识。
    pub id: &'static str,
    /// 持续时间（游戏毫秒）。
    pub duration_ms: u64,
    /// 效果等级（1 起算）。
    pub amplifier: u8,
}

/// 不死图腾成功免死后的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TotemOutcome {
    /// 消耗图腾所在的手槽（主手优先）。
    pub consumed_hand: TotemHand,
    /// 保护后保留的生命值（至少为 1）。
    pub revive_hp: u32,
    /// 是否清空目标身上的负面状态。
    pub clear_negative_statuses: bool,
    /// 需要施加的保护增益清单。
    pub buffs: [TotemBuffSpec; 3],
    /// 是否通知客户端播放保护触发演出。
    pub play_trigger_effect: bool,
}

/// 判断是否应触发不死图腾免死保护。
///
/// 规则：
/// - `current_hp == 0`（已死亡）或 `incoming_damage < current_hp`（非致命伤）时不触发；
/// - 优先消耗主手图腾，其次副手图腾；
/// - 虚空等不可豁免伤害由宿主通过 `allow_totem` 显式传入 `false` 屏蔽。
pub fn try_trigger_totem(
    current_hp: u32,
    incoming_damage: u32,
    main_hand_has_totem: bool,
    off_hand_has_totem: bool,
    allow_totem: bool,
) -> Option<TotemOutcome> {
    if !allow_totem || current_hp == 0 || incoming_damage < current_hp {
        return None;
    }
    let consumed_hand = if main_hand_has_totem {
        TotemHand::Main
    } else if off_hand_has_totem {
        TotemHand::Off
    } else {
        return None;
    };
    Some(TotemOutcome {
        consumed_hand,
        revive_hp: TOTEM_REVIVE_HP,
        clear_negative_statuses: true,
        buffs: [
            TotemBuffSpec {
                id: "regeneration",
                duration_ms: TOTEM_REGEN_DURATION_MS,
                amplifier: TOTEM_REGEN_AMPLIFIER,
            },
            TotemBuffSpec {
                id: "absorption",
                duration_ms: TOTEM_ABSORPTION_DURATION_MS,
                amplifier: TOTEM_ABSORPTION_AMPLIFIER,
            },
            TotemBuffSpec {
                id: "fire_resistance",
                duration_ms: TOTEM_FIRE_RES_DURATION_MS,
                amplifier: TOTEM_FIRE_RES_AMPLIFIER,
            },
        ],
        play_trigger_effect: true,
    })
}
