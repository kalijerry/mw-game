//! 纯底座告示牌与悬挂告示牌规则：全木种样式、正反双面 4 行文本、16 色染色、发光墨囊与蜂蜡锁定。
//!
//! 复用 `building_palette::DyeColor` 作为 16 色标准色板；提供确定性长度前缀 UTF-8 无损编解码。

mod codec;
mod types;

use crate::building_palette::DyeColor;

pub use types::{
    validate_sign_line, SignError, SignKind, SignSide, SignWood, MAX_SIGN_LINE_CHARS,
    SIGN_LINE_COUNT,
};

/// 告示牌单面状态：4 行文本、墨水颜色与发光标记。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignFace {
    lines: [String; SIGN_LINE_COUNT],
    ink_color: DyeColor,
    glowing: bool,
}

impl Default for SignFace {
    fn default() -> Self {
        Self {
            lines: std::array::from_fn(|_| String::new()),
            ink_color: DyeColor::Black,
            glowing: false,
        }
    }
}

impl SignFace {
    pub(super) fn from_parts(
        lines: [String; SIGN_LINE_COUNT],
        ink_color: DyeColor,
        glowing: bool,
    ) -> Self {
        Self {
            lines,
            ink_color,
            glowing,
        }
    }

    /// 读取全部 4 行只读切片。
    pub fn lines(&self) -> &[String; SIGN_LINE_COUNT] {
        &self.lines
    }

    /// 读取当前墨水颜色。
    pub fn ink_color(&self) -> DyeColor {
        self.ink_color
    }

    /// 当前面是否已涂抹发光墨囊。
    pub fn is_glowing(&self) -> bool {
        self.glowing
    }
}

/// 告示牌完整状态：形态、木种、正反双面与蜂蜡锁定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignState {
    kind: SignKind,
    wood: SignWood,
    front: SignFace,
    back: SignFace,
    waxed: bool,
}

impl SignState {
    pub(super) fn from_parts(
        kind: SignKind,
        wood: SignWood,
        front: SignFace,
        back: SignFace,
        waxed: bool,
    ) -> Self {
        Self {
            kind,
            wood,
            front,
            back,
            waxed,
        }
    }

    /// 创建空白告示牌（正反面默认黑色普通墨水，未打蜡）。
    pub fn new(kind: SignKind, wood: SignWood) -> Self {
        Self::from_parts(kind, wood, SignFace::default(), SignFace::default(), false)
    }

    /// 告示牌形态。
    pub fn kind(&self) -> SignKind {
        self.kind
    }

    /// 木种样式。
    pub fn wood(&self) -> SignWood {
        self.wood
    }

    /// 对应的基础方块键（如 `base:sign_oak`、`base:hanging_sign_cherry`）。
    pub fn block_key(&self) -> String {
        format!("base:{}_{}", self.kind.slug(), self.wood.slug())
    }

    /// 是否已使用蜂蜡锁定。
    pub fn is_waxed(&self) -> bool {
        self.waxed
    }

    /// 读取指定面状态。
    pub fn face(&self, side: SignSide) -> &SignFace {
        match side {
            SignSide::Front => &self.front,
            SignSide::Back => &self.back,
        }
    }

    fn face_mut(&mut self, side: SignSide) -> Result<&mut SignFace, SignError> {
        if self.waxed {
            return Err(SignError::SignWaxed);
        }
        Ok(match side {
            SignSide::Front => &mut self.front,
            SignSide::Back => &mut self.back,
        })
    }

    /// 设置指定面的单行文本；打蜡后拒绝修改。
    pub fn set_line(
        &mut self,
        side: SignSide,
        line: usize,
        text: impl Into<String>,
    ) -> Result<(), SignError> {
        let text = text.into();
        validate_sign_line(line, &text)?;
        self.face_mut(side)?.lines[line] = text;
        Ok(())
    }

    /// 一次性设置指定面的 4 行文本；校验全部通过且未打蜡才写入。
    pub fn set_lines(
        &mut self,
        side: SignSide,
        lines: [String; SIGN_LINE_COUNT],
    ) -> Result<(), SignError> {
        for (idx, text) in lines.iter().enumerate() {
            validate_sign_line(idx, text)?;
        }
        self.face_mut(side)?.lines = lines;
        Ok(())
    }

    /// 使用 16 色染料为指定面文本染色；颜色变化返回 `Ok(true)`。
    pub fn dye_face(&mut self, side: SignSide, color: DyeColor) -> Result<bool, SignError> {
        let face = self.face_mut(side)?;
        if face.ink_color == color {
            return Ok(false);
        }
        face.ink_color = color;
        Ok(true)
    }

    /// 为指定面涂抹发光墨囊提亮文字；状态变化返回 `Ok(true)`。
    pub fn apply_glow_ink(&mut self, side: SignSide) -> Result<bool, SignError> {
        let face = self.face_mut(side)?;
        if face.glowing {
            return Ok(false);
        }
        face.glowing = true;
        Ok(true)
    }

    /// 使用蜂蜡锁定告示牌；从未锁定变为锁定时返回 `true`。
    pub fn wax(&mut self) -> bool {
        if self.waxed {
            return false;
        }
        self.waxed = true;
        true
    }

    /// 编码为长度前缀 UTF-8 文本，可无损保留全部木种、双面 4 行 UTF-8 文本与属性。
    pub fn encode(&self) -> String {
        codec::encode_sign(self)
    }

    /// 从 [`Self::encode`] 文本解码并完整校验所有字段。
    pub fn decode(raw: &str) -> Result<Self, SignError> {
        codec::decode_sign(raw)
    }
}
