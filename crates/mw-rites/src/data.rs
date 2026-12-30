//! 仪式规则配置与版本化状态快照特征。

use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// A versioned snapshot of one rule object. No clocks or global state are read on restore.
pub trait RiteState: Serialize + DeserializeOwned + Sized {
    /// 校验反序列化或运行时的状态是否满足不变量。
    fn valid(&self) -> bool;
    /// 编码为带版本号（当前为 1）的 JSON 字节序列。
    fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&(1u8, self)).expect("finite integer state")
    }
    /// 从带版本号的 JSON 字节序列还原状态，版本不符或校验失败时返回错误。
    fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let (version, state): (u8, Self) =
            serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if version != 1 || !state.valid() {
            return Err("无效的仪式存档".into());
        }
        Ok(state)
    }
}

/// 环境祭台计分使用的各类植物权重。
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantWeights {
    /// 草类权重。
    pub grass: u32,
    /// 叶片权重。
    pub leaves: u32,
    /// 花卉权重。
    pub flowers: u32,
}

/// 祭坛容量与速度符文的单项加成配置。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Runes {
    /// 每枚容量符文增加的储量（毫升）。
    pub capacity_ml: u32,
    /// 每枚速度符文增加的灌注速度（毫升每秒）。
    pub speed_per_s: u32,
}
impl Runes {
    pub(crate) fn valid(&self) -> bool {
        (1..=(u32::MAX - 10000) / 12).contains(&self.capacity_ml)
            && (1..=(u32::MAX - 20) / 12).contains(&self.speed_per_s)
    }
}

/// 工具模块超限规则参数。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModuleRules {
    /// 常规等级上限，当前规则固定为 3。
    pub regular_max: u8,
    /// 两次超限各自的刚与炽消耗（均须大于 0）。
    pub over_cost: [u32; 2],
    /// 工具超限总负荷上限，当前规则固定为 3。
    pub load_max: u8,
}
impl ModuleRules {
    pub(crate) fn valid(&self) -> bool {
        self.regular_max == 3 && self.load_max == 3 && !self.over_cost.contains(&0)
    }
}
/// 示例物品的可复制标记配置。
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copyable {
    /// 皮革是否允许复制。
    pub leather: bool,
    /// 铁锭是否允许复制。
    pub iron_ingot: bool,
}

/// 仪式规则静态数据集合。
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiteData {
    /// 植物计分权重。
    pub plants: PlantWeights,
    /// 符文单项加成。
    pub runes: Runes,
    /// 模块超限规则。
    pub modules: ModuleRules,
    /// 可复制标记。
    pub copyable: Copyable,
}
impl RiteData {
    /// 解析并校验 JSON 字节中的仪式规则配置。
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let d: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if !d.modules.valid() || !d.runes.valid() {
            return Err("无效的符文或超限配置".into());
        }
        Ok(d)
    }
    /// 返回内置默认仪式规则配置。
    pub fn builtin() -> &'static Self {
        static DATA: std::sync::OnceLock<RiteData> = std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            Self::parse(include_bytes!("../data/rites.json")).expect("checked rites data")
        })
    }
}
