//! 16 色多形态烟花之星与 1–3 档烟花火箭的 `firework.v1` 载荷编解码。

use mw_items::{ItemRegistry, ItemStack};

/// 烟花之星物品键。
pub const FIREWORK_STAR_KEY: &str = "firework_star";
/// 一至三档烟花火箭物品键。
pub const FIREWORK_ROCKET_KEYS: [&str; 3] = [
    "firework_rocket_1",
    "firework_rocket_2",
    "firework_rocket_3",
];
/// 附加数据中存放烟花载荷的键。
pub const FIREWORK_DATA_KEY: &str = "firework.v1";

/// 16 色烟花调色板。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FireworkColor {
    /// 纯白。
    White = 0,
    /// 浅灰。
    Silver = 1,
    /// 深灰。
    Gray = 2,
    /// 曜黑。
    Black = 3,
    /// 绯红。
    Red = 4,
    /// 橙焰。
    Orange = 5,
    /// 金黄。
    Yellow = 6,
    /// 黄绿。
    Lime = 7,
    /// 翠绿。
    Green = 8,
    /// 青碧。
    Cyan = 9,
    /// 天蓝。
    Sky = 10,
    /// 蔚蓝。
    Blue = 11,
    /// 靛紫。
    Violet = 12,
    /// 绛紫。
    Magenta = 13,
    /// 粉霞。
    Pink = 14,
    /// 琥珀。
    Amber = 15,
}

impl FireworkColor {
    /// 全部 16 色顺序列表。
    pub const ALL: [Self; 16] = [
        Self::White,
        Self::Silver,
        Self::Gray,
        Self::Black,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Lime,
        Self::Green,
        Self::Cyan,
        Self::Sky,
        Self::Blue,
        Self::Violet,
        Self::Magenta,
        Self::Pink,
        Self::Amber,
    ];

    /// 从 0..=15 序号解析。
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// 对应 0..=15 序号。
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// sRGB 十六进制颜色值。
    pub const fn rgb_u8(self) -> [u8; 3] {
        match self {
            Self::White => [248, 248, 248],
            Self::Silver => [196, 200, 208],
            Self::Gray => [120, 126, 136],
            Self::Black => [40, 44, 52],
            Self::Red => [236, 68, 68],
            Self::Orange => [246, 140, 48],
            Self::Yellow => [248, 224, 72],
            Self::Lime => [146, 228, 72],
            Self::Green => [56, 184, 96],
            Self::Cyan => [56, 212, 212],
            Self::Sky => [104, 188, 248],
            Self::Blue => [68, 112, 240],
            Self::Violet => [148, 88, 240],
            Self::Magenta => [224, 76, 196],
            Self::Pink => [248, 148, 196],
            Self::Amber => [224, 168, 72],
        }
    }

    /// 归一化 RGB（`0.0..=1.0`）。
    pub fn rgb_f32(self) -> [f32; 3] {
        self.rgb_u8().map(|v| f32::from(v) / 255.0)
    }
}

/// 烟花之星爆裂形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FireworkShape {
    /// 球形均匀扩散。
    Ball = 0,
    /// 五角星放射扩散。
    Star = 1,
    /// 密集爆裂火花。
    Burst = 2,
    /// 闪烁星簇。
    Cluster = 3,
}

impl FireworkShape {
    /// 全部 4 种爆裂形态。
    pub const ALL: [Self; 4] = [Self::Ball, Self::Star, Self::Burst, Self::Cluster];

    /// 从 0..=3 编号解析。
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// 对应 0..=3 编号。
    pub const fn index(self) -> u8 {
        self as u8
    }
}

/// 烟花火箭或烟花之星的定制载荷。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FireworkPayload {
    /// 飞行时长档位（`1..=3`）。
    pub flight: u8,
    /// 主色（16 色之一）。
    pub color: FireworkColor,
    /// 爆裂形态。
    pub shape: FireworkShape,
    /// 是否带拖尾。
    pub trail: bool,
    /// 是否带闪烁。
    pub twinkle: bool,
}

impl Default for FireworkPayload {
    fn default() -> Self {
        Self {
            flight: 1,
            color: FireworkColor::Red,
            shape: FireworkShape::Ball,
            trail: true,
            twinkle: false,
        }
    }
}

/// 将烟花载荷编码为紧凑 4 字节 `[version, flight, color, flags_shape]`。
pub fn encode_firework(p: FireworkPayload) -> [u8; 4] {
    let flight = p.flight.clamp(1, 3);
    let flags = (p.shape.index() & 0x03) | (u8::from(p.trail) << 2) | (u8::from(p.twinkle) << 3);
    [1, flight, p.color.index(), flags]
}

/// 解码烟花载荷，拒绝无效版本、越界档位/颜色或保留位非零的数据。
pub fn decode_firework(bytes: &[u8]) -> Option<FireworkPayload> {
    let &[1, flight, color, flags] = bytes else {
        return None;
    };
    if !(1..=3).contains(&flight) || (flags >> 4) != 0 {
        return None;
    }
    Some(FireworkPayload {
        flight,
        color: FireworkColor::from_index(color)?,
        shape: FireworkShape::from_index(flags & 0x03)?,
        trail: (flags & 0x04) != 0,
        twinkle: (flags & 0x08) != 0,
    })
}

/// 若物品键属于烟花火箭，返回其飞行时长档位 `1..=3`。
pub fn firework_flight_tier(key: &str) -> Option<u8> {
    let short = key.strip_prefix("base:").unwrap_or(key);
    match short {
        "firework_rocket_1" => Some(1),
        "firework_rocket_2" => Some(2),
        "firework_rocket_3" => Some(3),
        _ => None,
    }
}

/// 从物品堆读取烟花载荷；未附加自定义载荷时按火箭物品键档位回退默认载荷。
pub fn payload_of_stack(reg: &ItemRegistry, stack: ItemStack) -> Option<FireworkPayload> {
    let tier = firework_flight_tier(&reg.get(stack.item).key)?;
    if let Some(raw) = reg.entry(stack, FIREWORK_DATA_KEY) {
        if let Some(mut parsed) = decode_firework(&raw) {
            parsed.flight = parsed.flight.max(tier);
            return Some(parsed);
        }
    }
    Some(FireworkPayload {
        flight: tier,
        color: match tier {
            1 => FireworkColor::Orange,
            2 => FireworkColor::Sky,
            _ => FireworkColor::Red,
        },
        shape: match tier {
            1 => FireworkShape::Ball,
            2 => FireworkShape::Star,
            _ => FireworkShape::Burst,
        },
        trail: true,
        twinkle: tier == 3,
    })
}

/// 将定制烟花载荷写入物品堆（原堆不变）。
pub fn with_firework_payload(
    reg: &ItemRegistry,
    stack: ItemStack,
    payload: FireworkPayload,
) -> ItemStack {
    reg.with_entry(
        stack,
        FIREWORK_DATA_KEY,
        Some(encode_firework(payload).to_vec()),
    )
}
