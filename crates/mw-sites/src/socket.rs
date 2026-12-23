//! 3D 端口/插槽基础几何类型与碰撞原语。
//!
//! 全部旋转采用 [`Rot4`] 查表置换 `(x, z)` 与 [`Dir6`]，零浮点三角函数；
//! 求解器实现位于 [`crate::socket_solve`] 并经本模块重导出。

use crate::graph::AbstractGraph;
use crate::ir::Rot4;
pub use crate::socket_solve::embed_dungeon;
use crate::templates::ModuleTemplate;

/// 启发式 DFS 最大回溯次数硬上限。
pub const MAX_BACKTRACKS: u32 = 64;
/// 单个地牢最大节点数硬上限。
pub const MAX_NODES: usize = 48;
/// 相邻地牢层之间的标准垂直落差（格）。
pub const LEVEL_HEIGHT: i16 = 10;

/// 6 向离散轴法向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dir6 {
    /// +X 方向。
    PosX,
    /// -X 方向。
    NegX,
    /// +Y 方向。
    PosY,
    /// -Y 方向。
    NegY,
    /// +Z 方向。
    PosZ,
    /// -Z 方向。
    NegZ,
}

impl Dir6 {
    /// 返回相反方向。
    pub const fn opposite(self) -> Self {
        match self {
            Self::PosX => Self::NegX,
            Self::NegX => Self::PosX,
            Self::PosY => Self::NegY,
            Self::NegY => Self::PosY,
            Self::PosZ => Self::NegZ,
            Self::NegZ => Self::PosZ,
        }
    }

    /// 返回单位整数法向向量。
    pub const fn normal(self) -> [i16; 3] {
        match self {
            Self::PosX => [1, 0, 0],
            Self::NegX => [-1, 0, 0],
            Self::PosY => [0, 1, 0],
            Self::NegY => [0, -1, 0],
            Self::PosZ => [0, 0, 1],
            Self::NegZ => [0, 0, -1],
        }
    }

    /// 按 [`Rot4`] 查表绕 Y 轴水平旋转法向。
    pub const fn rotate(self, rot: Rot4) -> Self {
        match (self, rot) {
            (d, Rot4::R0) => d,
            (Self::PosY, _) => Self::PosY,
            (Self::NegY, _) => Self::NegY,
            (Self::PosZ, Rot4::R90) => Self::NegX,
            (Self::NegX, Rot4::R90) => Self::NegZ,
            (Self::NegZ, Rot4::R90) => Self::PosX,
            (Self::PosX, Rot4::R90) => Self::PosZ,
            (Self::PosZ, Rot4::R180) => Self::NegZ,
            (Self::NegZ, Rot4::R180) => Self::PosZ,
            (Self::PosX, Rot4::R180) => Self::NegX,
            (Self::NegX, Rot4::R180) => Self::PosX,
            (Self::PosZ, Rot4::R270) => Self::PosX,
            (Self::PosX, Rot4::R270) => Self::NegZ,
            (Self::NegZ, Rot4::R270) => Self::NegX,
            (Self::NegX, Rot4::R270) => Self::PosZ,
        }
    }
}

/// 端口插槽兼容类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SocketClass {
    /// 大厅拱门。
    Arch,
    /// 竖井垂直口。
    Shaft,
    /// 引水渠口。
    Aqueduct,
    /// 窄通道口。
    Narrow,
}

impl SocketClass {
    /// 判定两类端口是否可直接对接。
    pub const fn compatible(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Arch, Self::Arch)
                | (Self::Arch, Self::Narrow)
                | (Self::Narrow, Self::Arch)
                | (Self::Narrow, Self::Narrow)
                | (Self::Shaft, Self::Shaft)
                | (Self::Aqueduct, Self::Aqueduct)
        )
    }
}

/// 模块化房间连接端口（纯整数局部坐标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Port {
    /// 相对于模块原点的局部端口位置。
    pub local: [i16; 3],
    /// 朝外法向（6 向离散枚举）。
    pub dir: Dir6,
    /// 插槽兼容类别。
    pub class: SocketClass,
    /// 开口宽度（格）。
    pub w: u8,
    /// 开口高度（格）。
    pub h: u8,
}

impl Port {
    /// 紧凑常量构造函数。
    pub const fn new(local: [i16; 3], dir: Dir6, class: SocketClass, w: u8, h: u8) -> Self {
        Self {
            local,
            dir,
            class,
            w,
            h,
        }
    }
}

/// 全部 4 个水平 90° 旋转档位。
pub const ALL_ROT4: [Rot4; 4] = [Rot4::R0, Rot4::R90, Rot4::R180, Rot4::R270];

/// 按 [`Rot4`] 绕 Y 轴纯整数旋转局部坐标（与 [`Dir6::rotate`] 一一对应）。
pub const fn rotate_xz(p: [i16; 3], rot: Rot4) -> [i16; 3] {
    match rot {
        Rot4::R0 => p,
        Rot4::R90 => [-p[2], p[1], p[0]],
        Rot4::R180 => [-p[0], p[1], -p[2]],
        Rot4::R270 => [p[2], p[1], -p[0]],
    }
}

/// 计算旋转并平移后的闭区间三维包围盒 `[min, max]`。
pub fn rotated_bounds(origin: [i16; 3], min: [i16; 3], max: [i16; 3], rot: Rot4) -> [[i16; 3]; 2] {
    let a = rotate_xz(min, rot);
    let b = rotate_xz(max, rot);
    [
        [
            origin[0] + a[0].min(b[0]),
            origin[1] + a[1].min(b[1]),
            origin[2] + a[2].min(b[2]),
        ],
        [
            origin[0] + a[0].max(b[0]),
            origin[1] + a[1].max(b[1]),
            origin[2] + a[2].max(b[2]),
        ],
    ]
}

/// 判定两个闭区间三维包围盒在 `pad` 净距下是否相交。
///
/// `pad = 0` 表示共享至少 1 格；`pad = 1` 表示间距不足 1 格即视为碰撞。
pub const fn aabb_intersects_padded(a: [[i16; 3]; 2], b: [[i16; 3]; 2], pad: i16) -> bool {
    a[0][0] - pad <= b[1][0]
        && a[1][0] + pad >= b[0][0]
        && a[0][1] - pad <= b[1][1]
        && a[1][1] + pad >= b[0][1]
        && a[0][2] - pad <= b[1][2]
        && a[1][2] + pad >= b[0][2]
}

/// 曼哈顿距离（纯整数）。
pub const fn manhattan3(a: [i16; 3], b: [i16; 3]) -> i32 {
    (a[0] as i32 - b[0] as i32).abs()
        + (a[1] as i32 - b[1] as i32).abs()
        + (a[2] as i32 - b[2] as i32).abs()
}

/// 已嵌入三维空间的单个房间模块实例。
#[derive(Clone, Copy, Debug)]
pub struct PlacedModule {
    /// 对应图节点标识。
    pub node_id: u16,
    /// 使用的房间模板。
    pub template: &'static ModuleTemplate,
    /// 相对于地牢锚点的模块原点。
    pub origin: [i16; 3],
    /// 模块水平旋转档位。
    pub rot: Rot4,
    /// 世界相对闭区间包围盒 `[min, max]`。
    pub bounds: [[i16; 3]; 2],
}

impl PlacedModule {
    /// 返回第 `idx` 个端口变换到地牢相对坐标后的 `(位置, 朝外法向)`。
    pub fn world_port(&self, idx: usize) -> ([i16; 3], Dir6) {
        let p = self.template.ports[idx];
        let rp = rotate_xz(p.local, self.rot);
        (
            [
                self.origin[0] + rp[0],
                self.origin[1] + rp[1],
                self.origin[2] + rp[2],
            ],
            p.dir.rotate(self.rot),
        )
    }
}

/// 已物理贴合的一对端口门洞记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockedLink {
    /// 父节点标识。
    pub from: u16,
    /// 子节点标识。
    pub to: u16,
    /// 父端门洞中心坐标。
    pub from_pos: [i16; 3],
    /// 子端门洞中心坐标。
    pub to_pos: [i16; 3],
    /// 父端朝外法向。
    pub dir: Dir6,
    /// 门洞宽（格）。
    pub w: u8,
    /// 门洞高（格）。
    pub h: u8,
}

/// 端口图嵌入结果。
#[derive(Clone, Debug)]
pub struct Embedding {
    /// 实际使用的抽象图（降级时为简化子文法）。
    pub graph: AbstractGraph,
    /// 是否发生确定性降级。
    pub degraded: bool,
    /// 消耗的回溯次数。
    pub backtracks: u32,
    /// 已放置房间列表（按 `node_id` 升序）。
    pub modules: Vec<PlacedModule>,
    /// 已物理贴合的边列表。
    pub docked: Vec<DockedLink>,
}
