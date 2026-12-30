//! 告示牌形态、木种、错误类型与单行校验规则。

/// 单面告示牌固定行数。
pub const SIGN_LINE_COUNT: usize = 4;

/// 单行文本最大字符数（按 Unicode 标量值计）。
pub const MAX_SIGN_LINE_CHARS: usize = 24;

/// 告示牌悬挂形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SignKind {
    /// 普通告示牌（立于地面或贴墙）。
    Standing = 0,
    /// 悬挂告示牌（悬吊于方块下方或侧挂）。
    Hanging = 1,
}

impl SignKind {
    /// 形态短标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Standing => "sign",
            Self::Hanging => "hanging_sign",
        }
    }

    /// 紧凑编码值。
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// 由编码值解析形态。
    pub const fn from_code(code: u8) -> Result<Self, SignError> {
        match code {
            0 => Ok(Self::Standing),
            1 => Ok(Self::Hanging),
            _ => Err(SignError::InvalidEncoding("unknown sign kind")),
        }
    }
}

/// 告示牌木种样式全集。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SignWood {
    /// 橡木。
    Oak = 0,
    /// 云杉木。
    Spruce = 1,
    /// 白桦木。
    Birch = 2,
    /// 丛林木。
    Jungle = 3,
    /// 金合欢木。
    Acacia = 4,
    /// 深色橡木。
    DarkOak = 5,
    /// 红树木。
    Mangrove = 6,
    /// 樱花木。
    Cherry = 7,
    /// 竹木。
    Bamboo = 8,
    /// 浅色橡木。
    PaleOak = 9,
    /// 绯红菌木。
    Crimson = 10,
    /// 诡异菌木。
    Warped = 11,
}

impl SignWood {
    /// 全部 12 种木种，按固定顺序排列。
    pub const ALL: [Self; 12] = [
        Self::Oak,
        Self::Spruce,
        Self::Birch,
        Self::Jungle,
        Self::Acacia,
        Self::DarkOak,
        Self::Mangrove,
        Self::Cherry,
        Self::Bamboo,
        Self::PaleOak,
        Self::Crimson,
        Self::Warped,
    ];

    /// 木种短标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Oak => "oak",
            Self::Spruce => "spruce",
            Self::Birch => "birch",
            Self::Jungle => "jungle",
            Self::Acacia => "acacia",
            Self::DarkOak => "dark_oak",
            Self::Mangrove => "mangrove",
            Self::Cherry => "cherry",
            Self::Bamboo => "bamboo",
            Self::PaleOak => "pale_oak",
            Self::Crimson => "crimson",
            Self::Warped => "warped",
        }
    }

    /// 紧凑编码值。
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// 由编码值解析木种。
    pub fn from_code(code: u8) -> Result<Self, SignError> {
        Self::ALL
            .get(usize::from(code))
            .copied()
            .ok_or(SignError::InvalidEncoding("unknown sign wood"))
    }
}

/// 告示牌正反面。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SignSide {
    /// 正面。
    Front,
    /// 背面。
    Back,
}

/// 告示牌规则与编解码错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignError {
    /// 行下标超出 `0..4`。
    LineOutOfBounds(usize),
    /// 单行字符数超过 [`MAX_SIGN_LINE_CHARS`]。
    LineTooLong {
        /// 行下标。
        line: usize,
        /// 实际字符数。
        chars: usize,
        /// 允许上限。
        max: usize,
    },
    /// 行内包含控制字符（含换行符）。
    InvalidControlChar {
        /// 行下标。
        line: usize,
        /// 非法字符。
        ch: char,
    },
    /// 告示牌已打蜡锁定，禁止修改文本、染色或提亮。
    SignWaxed,
    /// 编解码格式非法。
    InvalidEncoding(&'static str),
}

/// 校验单行文本字符数与控制字符合法性。
pub fn validate_sign_line(line: usize, text: &str) -> Result<(), SignError> {
    if line >= SIGN_LINE_COUNT {
        return Err(SignError::LineOutOfBounds(line));
    }
    let chars = text.chars().count();
    if chars > MAX_SIGN_LINE_CHARS {
        return Err(SignError::LineTooLong {
            line,
            chars,
            max: MAX_SIGN_LINE_CHARS,
        });
    }
    if let Some(ch) = text.chars().find(|c| c.is_control()) {
        return Err(SignError::InvalidControlChar { line, ch });
    }
    Ok(())
}
