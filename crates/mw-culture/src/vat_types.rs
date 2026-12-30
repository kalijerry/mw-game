//! 培养罐推进使用的停滞原因、宿主交互接口与结果报告类型。

use mw_genome::Space;

/// 培养罐无法启动或继续当前批次的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VatStall {
    /// 尚未接种有效菌种。
    NoStrain,
    /// 菌群量不足以组成一组。
    Colony {
        /// 当前菌群量。
        have: u32,
        /// 每组所需菌群量。
        need: u32,
    },
    /// 温区偏离最适温度过大。
    Temp {
        /// 最适温区与当前温区之差（正值表示偏低）。
        below: i8,
    },
    /// 供电不足。
    Power {
        /// 当前可用功率，单位为瓦。
        have: u32,
        /// 本批所需功率，单位为瓦。
        need: u32,
    },
    /// 输入物料不足。
    Input {
        /// 缺少的物料标识。
        item: String,
        /// 缺少的数量。
        missing: u32,
    },
    /// 输出空间不足，列出各受限物料与缺口。
    Space(Vec<(String, u32)>),
}

/// 培养罐与宿主交互的供电、环境、库存与空间接口；单次调用期间库存须稳定且预检后须保证扣料成功。
pub trait VatIo {
    /// 返回当前可用功率，单位为瓦。
    fn power_w(&self) -> u32;
    /// 返回所在区域的环境温区档位。
    fn region_temp(&self) -> u8;
    /// 返回当前是否持续供给营养液。
    fn nutrient_supplied(&self) -> bool;
    /// 返回输出空间的查询接口。
    fn space(&self) -> &dyn Space;
    /// 返回指定物料当前库存数量。
    fn have(&self, item: &str) -> u32;
    /// 扣除指定数量的物料，成功返回 `true`。
    fn take(&mut self, item: &str, n: u32) -> bool;
}

/// 单次推进培养罐返回的产出、耗能与停滞报告。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VatReport {
    /// 本次推进完成批次后产出的物料及数量。
    pub produced: Vec<(String, u32)>,
    /// 本次推进累计消耗的能量（功率乘以游戏毫秒）。
    pub power_ms: u64,
    /// 若培养罐停滞，则记录停滞原因。
    pub stall: Option<VatStall>,
}
