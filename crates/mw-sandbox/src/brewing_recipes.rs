//! 纯底座药水规格、底液转换、发酵反转、喷溅/滞留升级与载荷编解码。
//!
//! 效果编号与 `mw_vitals::StatusKind::code`（1..=40）严格一致，无需让 `mw-sandbox` 依赖 `mw-vitals`。

mod table;
pub use table::{brew_step, invert_effect};

/// 药水物品上携带载荷的域名。
pub const POTION_PAYLOAD_DOMAIN: &str = "base:potion";
/// 药水载荷编码版本。
pub const POTION_PAYLOAD_VERSION: u8 = 1;

/// 默认效果药水时长（毫秒，3 分钟）。
pub const DEFAULT_DURATION_MS: u64 = 180_000;
/// 延长版药水时长（毫秒，8 分钟）。
pub const EXTENDED_DURATION_MS: u64 = 480_000;
/// 强化版药水时长（毫秒，1 分 30 秒）。
pub const STRONG_DURATION_MS: u64 = 90_000;
/// 滞留药水时长衰减倍率：1/4。
pub const LINGERING_TIME_DIV: u64 = 4;
/// 霜冻药水默认时长（毫秒，20 秒）。
pub const FROST_DURATION_MS: u64 = 20_000;

/// 常见状态效果稳定编号（与 `mw_vitals::StatusKind::code` 对齐）。
pub mod effect_code {
    /// 防火。
    pub const FIRE_RESIST: u8 = 1;
    /// 再生。
    pub const REGENERATION: u8 = 2;
    /// 夜视。
    pub const NIGHT_VISION: u8 = 3;
    /// 中毒。
    pub const POISON: u8 = 4;
    /// 力量。
    pub const STRENGTH: u8 = 5;
    /// 缓降。
    pub const SLOW_FALLING: u8 = 6;
    /// 迅捷。
    pub const SPEED: u8 = 7;
    /// 水下呼吸。
    pub const WATER_BREATHING: u8 = 8;
    /// 缓慢。
    pub const SLOWNESS: u8 = 9;
    /// 瞬间治疗。
    pub const INSTANT_HEALTH: u8 = 12;
    /// 瞬间伤害。
    pub const INSTANT_DAMAGE: u8 = 13;
    /// 跳跃提升。
    pub const JUMP_BOOST: u8 = 14;
    /// 隐身。
    pub const INVISIBILITY: u8 = 17;
    /// 虚弱。
    pub const WEAKNESS: u8 = 21;
    /// 霜冻。
    pub const FROSTBITE: u8 = 40;
}

/// 药水形态：饮用、喷溅投掷、滞留云雾。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PotionForm {
    /// 普通饮用药水。
    Drink,
    /// 可投掷喷溅药水。
    Splash,
    /// 可投掷滞留云雾药水。
    Lingering,
}

impl PotionForm {
    /// 稳定编码。
    pub const fn code(self) -> u8 {
        match self {
            Self::Drink => 0,
            Self::Splash => 1,
            Self::Lingering => 2,
        }
    }

    /// 解码；非法值返回 `None`。
    pub const fn from_code(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::Drink,
            1 => Self::Splash,
            2 => Self::Lingering,
            _ => return None,
        })
    }

    /// 对应的物品键名。
    pub const fn item_key(self) -> &'static str {
        match self {
            Self::Drink => "potion",
            Self::Splash => "splash_potion",
            Self::Lingering => "lingering_potion",
        }
    }
}

/// 炼药瓶中盛放的基础底液或成品药水。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrewBottle {
    /// 水瓶。
    Water,
    /// 奇异底液。
    Awkward,
    /// 平凡底液。
    Mundane,
    /// 浑浊底液。
    Thick,
    /// 带效果的药水。
    Potion {
        /// 对应 `StatusKind::code()`。
        effect: u8,
        /// 等级增幅（0 为一级，1 为二级）。
        amplifier: u8,
        /// 持续时间（毫秒）；瞬间效果为 0。
        duration_ms: u64,
        /// 形态。
        form: PotionForm,
        /// 是否已延长时长。
        extended: bool,
    },
}

impl BrewBottle {
    /// 是否为瞬间结算型效果。
    pub const fn is_instant_effect(effect: u8) -> bool {
        effect == effect_code::INSTANT_HEALTH || effect == effect_code::INSTANT_DAMAGE
    }

    /// 对应物品键名（若未细分则用于槽位展示与返还）。
    pub const fn item_key(self) -> &'static str {
        match self {
            Self::Water => "water_bottle",
            Self::Awkward => "awkward_base",
            Self::Mundane => "mundane_base",
            Self::Thick => "thick_base",
            Self::Potion {
                effect: effect_code::FROSTBITE,
                form: PotionForm::Drink,
                ..
            } => "frost_potion",
            Self::Potion { form, .. } => form.item_key(),
        }
    }

    /// 固定 12 字节或 1 字节编码，供存档与物品载荷复用。
    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::Water => vec![0],
            Self::Awkward => vec![1],
            Self::Mundane => vec![2],
            Self::Thick => vec![3],
            Self::Potion {
                effect,
                amplifier,
                duration_ms,
                form,
                extended,
            } => {
                let mut out = Vec::with_capacity(12);
                out.push(4);
                out.push(effect);
                out.push(amplifier);
                out.push(form.code() | (u8::from(extended) << 2));
                out.extend_from_slice(&duration_ms.to_le_bytes());
                out
            }
        }
    }

    /// 解码 [`Self::encode`] 产出的字节。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0] => Some(Self::Water),
            [1] => Some(Self::Awkward),
            [2] => Some(Self::Mundane),
            [3] => Some(Self::Thick),
            [4, effect, amplifier, flags, rest @ ..] if rest.len() == 8 => {
                if *effect == 0 || *effect > 40 || (*flags & !0b111) != 0 {
                    return None;
                }
                let form = PotionForm::from_code(*flags & 0b11)?;
                let extended = *flags & 0b100 != 0;
                let duration_ms = u64::from_le_bytes(rest.try_into().ok()?);
                Some(Self::Potion {
                    effect: *effect,
                    amplifier: *amplifier,
                    duration_ms,
                    form,
                    extended,
                })
            }
            _ => None,
        }
    }
}

/// 去掉可选 `base:` 前缀后的短物品键。
pub(crate) fn short_key(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 判断物品是否为牛奶桶（饮用后清空全部状态效果并返还空桶）。
pub fn is_milk_bucket(key: &str) -> bool {
    short_key(key) == "milk_bucket"
}

/// 从物品键推断默认瓶装内容（仅用于放入炼药台/炼药锅）。
pub fn bottle_from_key(key: &str) -> Option<BrewBottle> {
    match short_key(key) {
        "water_bottle" => Some(BrewBottle::Water),
        "awkward_base" => Some(BrewBottle::Awkward),
        "mundane_base" => Some(BrewBottle::Mundane),
        "thick_base" => Some(BrewBottle::Thick),
        "frost_potion" => Some(BrewBottle::Potion {
            effect: effect_code::FROSTBITE,
            amplifier: 0,
            duration_ms: FROST_DURATION_MS,
            form: PotionForm::Drink,
            extended: false,
        }),
        _ => None,
    }
}
