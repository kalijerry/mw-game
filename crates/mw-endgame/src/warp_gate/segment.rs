//! 跃迁门的四个分段。

/// 跃迁门的 4 个模块化分段，分别对应不同工厂群的终局产出。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpSegment {
    /// 结构段（水泥基座、钢铁骨架、铝环壳、光学窗与耐压舱）。
    Structure,
    /// 能源段（铜母线、核电主电源、光伏备电、储能环与密封燃料）。
    Power,
    /// 控制段（控制芯片、处理模组、控制板、指挥屏与解算核心）。
    Control,
    /// 施工段（装配机器人、运输车队、高空吊装与轨道段发射）。
    Assembly,
}

impl WarpSegment {
    /// 全部 4 个分段的固定顺序。
    pub const ALL: [WarpSegment; 4] = [
        WarpSegment::Structure,
        WarpSegment::Power,
        WarpSegment::Control,
        WarpSegment::Assembly,
    ];

    /// 物品稳定键名（不含 `base:` 前缀）。
    pub fn item_key(self) -> &'static str {
        match self {
            WarpSegment::Structure => "warp_seg_structure",
            WarpSegment::Power => "warp_seg_power",
            WarpSegment::Control => "warp_seg_control",
            WarpSegment::Assembly => "warp_seg_assembly",
        }
    }

    /// 完整物品标识（含 `base:` 前缀）。
    pub fn item_id(self) -> &'static str {
        match self {
            WarpSegment::Structure => "base:warp_seg_structure",
            WarpSegment::Power => "base:warp_seg_power",
            WarpSegment::Control => "base:warp_seg_control",
            WarpSegment::Assembly => "base:warp_seg_assembly",
        }
    }

    /// 按稳定键名（允许带或不带 `base:` 前缀）反查分段。
    pub fn from_item_key(key: &str) -> Option<Self> {
        let bare = key.strip_prefix("base:").unwrap_or(key);
        Self::ALL.into_iter().find(|s| s.item_key() == bare)
    }

    /// 分段在位掩码中的比特位。
    pub fn bit(self) -> u8 {
        1 << (self as u8)
    }
}
