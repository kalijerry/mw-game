//! 超分算法与自研神经修正模型选择枚举。

use serde::{Deserialize, Serialize};

/// 时域超分用哪种算法。存盘用名字，认不出的名字按自研的。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum UpscaleMethod {
    /// 各家显卡都能用的算法。
    General,
    /// 自研的，按方块世界定制；静止画面更清楚，也更快，通用算法用不了的电脑也能用。
    #[default]
    Own,
    /// XeSS-SR，要玩家自己把库文件放到游戏旁边。
    XessSr,
    /// 实验性时域模型，每边固定放大两倍。
    Ai,
    /// 自研神经修正超分（叠加在通用超分之上，每边固定放大两倍）。
    Neural,
}

impl From<String> for UpscaleMethod {
    fn from(name: String) -> Self {
        match name.as_str() {
            "ai" => Self::Ai,
            "general" => Self::General,
            "neural" => Self::Neural,
            "xess_sr" => Self::XessSr,
            _ => Self::Own,
        }
    }
}

/// 自研神经修正超分使用的网络版本。存盘用名字，旧存档或认不出的名字按第二代。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum NeuralModel {
    /// 第一代修正 U-Net（37,852 参数）。
    V1,
    /// 第二代递归特征修正网络（15,384 参数，4K 低显存）。
    #[default]
    V2,
}

impl NeuralModel {
    /// 在分段选择器与语言包中的显示键。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::V1 => "settings.val.neural_v1",
            Self::V2 => "settings.val.neural_v2",
        }
    }

    /// 切换为另一代神经模型。
    pub const fn next(self) -> Self {
        match self {
            Self::V1 => Self::V2,
            Self::V2 => Self::V1,
        }
    }
}

impl From<String> for NeuralModel {
    fn from(name: String) -> Self {
        match name.as_str() {
            "v1" => Self::V1,
            _ => Self::V2,
        }
    }
}
