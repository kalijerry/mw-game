//! 设施信号槽位语义角色、纯底座回退策略与跨包只读语义标签。
//!
//! 统一承载地牢端口图（`SignalRole` / `SlotFallback` / 遗迹标签）
//! 与聚落蓝图（农田/货场/公共锚点/住宅/工坊标签）的语义标识，零外部玩法包依赖。

/// 可选信号机关槽位语义角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SignalRole {
    /// 拉杆。
    Lever,
    /// 按钮。
    Button,
    /// 压力板。
    PressurePlate,
    /// 信号导线。
    Wire,
    /// 信号锁存器。
    Latch,
    /// 信号灯。
    Lamp,
}

/// 无 `mw-circuit` 注入时信号槽位的纯底座回退策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlotFallback {
    /// 遗迹标石提示符。
    Marker,
    /// 火把提示符。
    Torch,
    /// 手动木门。
    Door,
    /// 手动活板门。
    Hatch,
    /// 可挖掘裂纹遗迹砖。
    CrackedBrick,
}

/// 房间、地块与设施的只读语义标签（可映射至 `Piece::Fixture.tag`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum Tag {
    /// 农田预留院落（底座表现为泥土/水沟/栅栏/野花；装有 `farm` 包时可升级为活态耕地）。
    FarmPlot = 0,
    /// 平坦 `7×7` 货场坪（底座为普通货场，预留给未来工厂拓展岗位）。
    CargoYard = 1,
    /// 公共核心锚点区。
    CivicAnchor = 2,
    /// 居民住宅地块。
    Home = 3,
    /// 工坊地块。
    Workshop = 4,
    /// 低光挑战室锚点（供可选战斗模块读取）。
    DarkChamber = 0x1001,
    /// 档案槽位锚点。
    ArchiveSlot = 0x1002,
    /// 铭刻祭坛锚点。
    InscriptionAltar = 0x1003,
}

impl Tag {
    /// 转换为 `Piece::Fixture.tag` 使用的 16 位标签值。
    pub const fn as_u16(self) -> u16 {
        self as u16
    }

    /// 从 16 位标签值还原语义标签（未知值返回 `None`）。
    pub const fn from_u16(val: u16) -> Option<Self> {
        match val {
            0 => Some(Self::FarmPlot),
            1 => Some(Self::CargoYard),
            2 => Some(Self::CivicAnchor),
            3 => Some(Self::Home),
            4 => Some(Self::Workshop),
            0x1001 => Some(Self::DarkChamber),
            0x1002 => Some(Self::ArchiveSlot),
            0x1003 => Some(Self::InscriptionAltar),
            _ => None,
        }
    }
}
