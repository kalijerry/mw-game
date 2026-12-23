//! 紧凑长方体与参数化 `Piece` 中间表示定义。
//!
//! 所有坐标均为相对于站点锚点 `anchor` 的纯整数局部坐标。

pub use crate::compile::{compile_site_pieces, smoke_pieces, ChunkOp, CompiledSite};
use crate::palette::MatToken;

/// 水平轴向（用于拱券等方向性几何原语）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis2 {
    /// 沿 X 轴展开。
    X,
    /// 沿 Z 轴展开。
    Z,
}

/// 绕 Y 轴的 90° 整数旋转档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rot4 {
    /// 0°（默认朝北）。
    R0,
    /// 顺时针 90°。
    R90,
    /// 顺时针 180°。
    R180,
    /// 顺时针 270°。
    R270,
}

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

/// 房间与设施的只读语义标签（映射至 `Piece::Fixture.tag`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum Tag {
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
            0x1001 => Some(Self::DarkChamber),
            0x1002 => Some(Self::ArchiveSlot),
            0x1003 => Some(Self::InscriptionAltar),
            _ => None,
        }
    }
}

/// 交互设施与语义标记种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FixtureKind {
    /// 照明灯笼。
    Lantern,
    /// 地面火把。
    Torch,
    /// 篝火。
    Campfire,
    /// 青铜钟。
    Bell,
    /// 工作台。
    Workbench,
    /// 熔炉。
    Furnace,
    /// 普通储物箱。
    Chest,
    /// 遗迹封存宝箱（`UNBREAKABLE` 契约块）。
    SealedChest,
    /// 遗迹封印档案柜（`UNBREAKABLE` 契约块）。
    SealedArchive,
    /// 可选信号灯（无 `mw-circuit` 注入时回退为灯笼）。
    SignalLamp,
    /// 可选信号机关槽位（无 `mw-circuit` 注入时按 `fallback` 确定性回退为纯底座方块）。
    SignalSlot {
        /// 信号元件角色。
        role: SignalRole,
        /// 纯底座回退方案。
        fallback: SlotFallback,
    },
}

/// 固定 6 遍栅格化阶段顺序（严禁依赖哈希迭代顺序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pass {
    /// Pass A：地下开挖与入口切挖。
    Excavate = 0,
    /// Pass B：坡地基座与桥墩。
    Foundation = 1,
    /// Pass C：主体结构外壳。
    Shell = 2,
    /// Pass D：交互设施与装饰。
    Fixtures = 3,
    /// Pass E：风化与生态侵蚀。
    Weathering = 4,
    /// Pass F：安全兜底。
    Safety = 5,
}

impl Pass {
    /// 严格升序的 6 遍绘制清单。
    pub const ALL: [Pass; 6] = [
        Pass::Excavate,
        Pass::Foundation,
        Pass::Shell,
        Pass::Fixtures,
        Pass::Weathering,
        Pass::Safety,
    ];
}

/// `Piece::Cuboid.flags` 位标志：标记为“穿透外壳的开洞空气”（门洞、隧道口、竖井通道）。
///
/// 编译器会在 `Pass::Shell` 后剔除落在该包围盒内的外壳块，避免门洞被墙板重新封死。
pub const FLAG_CARVE_OPENING: u8 = 1;

/// 紧凑几何原语（纯整数坐标，相对站点原点）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// 实心或外壳长方体；`flags` 预留 X/Z 镜像位（对齐长方体数据压缩思路）。
    Cuboid {
        /// 局部最小角 `[x, y, z]`（含）。
        min: [i16; 3],
        /// 局部最大角 `[x, y, z]`（含）。
        max: [i16; 3],
        /// 语义材质令牌。
        token: MatToken,
        /// 预留标志位（如镜像对称）。
        flags: u8,
    },
    /// 空心房体：一次表达六面墙板与可选空气内腔。
    HollowBox {
        /// 局部最小角 `[x, y, z]`（含）。
        min: [i16; 3],
        /// 局部最大角 `[x, y, z]`（含）。
        max: [i16; 3],
        /// 墙体语义材质令牌。
        wall: MatToken,
        /// 是否将内腔置为空气。
        air: bool,
    },
    /// 参数化整数抛物拱（S2 完善栅格化）。
    Arch {
        /// 拱脚起点局部坐标。
        origin: [i16; 3],
        /// 跨度。
        span: u8,
        /// 矢高。
        rise: u8,
        /// 进深。
        depth: u8,
        /// 展开轴向。
        axis: Axis2,
        /// 材质令牌。
        token: MatToken,
    },
    /// 参数化圆柱/圆环/穹顶截面（S2 完善栅格化）。
    Ring {
        /// 底面中心局部坐标。
        base: [i16; 3],
        /// 半径。
        radius: u8,
        /// 高度。
        height: u8,
        /// 环厚。
        thickness: u8,
        /// 材质令牌。
        token: MatToken,
    },
    /// 参数化楼梯（S2 完善栅格化）。
    Stair {
        /// 起点局部坐标。
        from: [i16; 3],
        /// 终点局部坐标。
        to: [i16; 3],
        /// 楼梯宽度。
        width: u8,
        /// 是否螺旋上升。
        spiral: bool,
        /// 材质令牌。
        token: MatToken,
    },
    /// 交互设施与语义标记。
    Fixture {
        /// 设施局部坐标。
        pos: [i16; 3],
        /// 朝向。
        rot: Rot4,
        /// 设施种类。
        kind: FixtureKind,
        /// 语义扩展标签。
        tag: u16,
    },
}
