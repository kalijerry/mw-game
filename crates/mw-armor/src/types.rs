//! 载具各向异性装甲共享纯数据契约与错误定义。
//!
//! 本模块冻结跨波次共用的标识符、拓扑输入、条带/接缝/止裂锚点描述与事件枚举。
//! 所有动态损伤字段仅存于运行期稀疏侧车，不混入 [`CellInput`] 拓扑输入。
use mw_physics::{ArmorMaterialDef, MaterialId, PhysicsError};
use std::fmt;

/// 载具局部格子坐标 `[x, y, z]`（非世界坐标 `Coord`，单车格数上限 `4096`）。
pub type LocalCell = [i32; 3];

/// 装甲条带主轴方向（板材面内纤维/轧制强化轴 `u`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripAxis {
    /// 沿载具局部 `X` 轴。
    X,
    /// 沿载具局部 `Y` 轴。
    Y,
    /// 沿载具局部 `Z` 轴。
    Z,
}

impl StripAxis {
    /// 返回轴下标（`X => 0`, `Y => 1`, `Z => 2`）。
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    /// 返回对应的单位方向向量。
    #[must_use]
    pub const fn unit_vec(self) -> [i8; 3] {
        match self {
            Self::X => [1, 0, 0],
            Self::Y => [0, 1, 0],
            Self::Z => [0, 0, 1],
        }
    }

    /// 判断两根条带主轴是否正交（`0°/90°`）。
    #[must_use]
    pub const fn is_orthogonal_to(self, other: Self) -> bool {
        self.index() != other.index()
    }

    /// 返回该轴与板面法线 `normal` 构成的整数点积。
    #[must_use]
    pub const fn dot_normal(self, normal: [i8; 3]) -> i8 {
        normal[self.index()]
    }

    /// 计算与当前轴和板面单位法线同时正交的板面横向单位偏移。
    ///
    /// 调用方须保证 `normal` 为基向量且与 `self` 正交。
    #[must_use]
    pub const fn transverse_offset(self, normal: [i8; 3]) -> [i32; 3] {
        let u = self.unit_vec();
        let x = u[1] as i32 * normal[2] as i32 - u[2] as i32 * normal[1] as i32;
        let y = u[2] as i32 * normal[0] as i32 - u[0] as i32 * normal[2] as i32;
        let z = u[0] as i32 * normal[1] as i32 - u[1] as i32 * normal[0] as i32;
        [x, y, z]
    }
}

/// 拓扑编译生成的条带标识（在同一拓扑内单调确定性编号）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StripId(pub u32);

/// 拓扑编译生成的平行条带接缝边标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SeamId(pub u32);

/// 自动止裂或战地补丁生成的锚点标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnchorId(pub u32);

/// 止裂锚点来源分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorKind {
    /// 两层正交 `0°/90°` 交叉叠层板材自动形成的止裂锚点。
    CrossPly,
    /// 两块法线正交的相交板材（如舱壁/甲板交界）自动形成的止裂锚点。
    IntersectingPlate,
    /// 战地维修横向贴装补丁板生成的局部止裂锚点。
    FieldPatch,
}

/// 拓扑编译的单格纯净输入描述符（不含任何运行期损伤）。
#[derive(Clone, Debug, PartialEq)]
pub struct CellInput {
    /// 载具局部格子坐标。
    pub cell: LocalCell,
    /// 装甲材料标识。
    pub material: MaterialId,
    /// 板材条带主轴 `u`（须与 `plate_normal` 正交）。
    pub axis: StripAxis,
    /// 板材基向单位法线（必须为六向基向量之一）。
    pub plate_normal: [i8; 3],
    /// 板材厚度 `t`（单位：格，须为正有限数）。
    pub thickness: f32,
    /// 静态各向异性装甲材料描述符。
    pub armor_def: ArmorMaterialDef,
}

/// 编译后的一条连续同轴装甲条带。
#[derive(Clone, Debug, PartialEq)]
pub struct StripInfo {
    /// 确定性条带标识。
    pub id: StripId,
    /// 条带材料标识。
    pub material: MaterialId,
    /// 条带主轴方向 `u`。
    pub axis: StripAxis,
    /// 板材基向单位法线。
    pub plate_normal: [i8; 3],
    /// 属于该条带的局部格子列表（按字典序升序排列）。
    pub cells: Vec<LocalCell>,
    /// 条带横向宽度（格数，当前单格条带为 `1`）。
    pub width_cells: u32,
    /// 条带代表厚度 `t`（单位：格）。
    pub thickness: f32,
    /// 经正交叠层与相交板材自动支撑切分后的有效无支撑跨距 `L_eff`。
    pub effective_span: f32,
    /// 关联到该条带的止裂锚点列表（升序去重）。
    pub anchor_ids: Vec<AnchorId>,
    /// 该条带引用的静态材料描述符。
    pub armor_def: ArmorMaterialDef,
}

/// 两条平行相邻条带之间编译出的单格级接缝边。
#[derive(Clone, Debug, PartialEq)]
pub struct SeamEdge {
    /// 确定性接缝标识。
    pub id: SeamId,
    /// 规范序左侧条带标识。
    pub strip_a: StripId,
    /// 规范序右侧条带标识。
    pub strip_b: StripId,
    /// 规范序较低坐标的相邻格。
    pub cell_a: LocalCell,
    /// 规范序较高坐标的相邻格。
    pub cell_b: LocalCell,
    /// 接缝延伸方向（与两侧条带主轴平行）。
    pub axis: StripAxis,
    /// 接缝边长度 `l_s`（单位：格）。
    pub length: f32,
    /// 接缝代表厚度 `t`（取两侧板厚均值）。
    pub thickness: f32,
    /// 接缝基础效率 `eta`（取两侧材料接缝效率最小值）。
    pub efficiency: f32,
    /// 该接缝是否被自动正交叠层或相交板材止裂锚点拦截。
    pub is_arrested: bool,
}

/// 自动识别或维修生成的正交/相交止裂锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrossPlyAnchor {
    /// 确定性锚点标识。
    pub id: AnchorId,
    /// 锚点来源分类。
    pub kind: AnchorKind,
    /// 规范序第一侧条带标识。
    pub strip_a: StripId,
    /// 规范序第二侧条带标识。
    pub strip_b: StripId,
    /// 规范序第一侧接触格。
    pub cell_a: LocalCell,
    /// 规范序第二侧接触格。
    pub cell_b: LocalCell,
    /// 接触点在 `strip_a` 主轴上的支撑站位坐标。
    pub support_coord_a: i32,
    /// 接触点在 `strip_b` 主轴上的支撑站位坐标。
    pub support_coord_b: i32,
}

/// 装甲求解与拓扑/维修阶段产生的确定性事件。
#[derive(Clone, Debug, PartialEq)]
pub enum ArmorEvent {
    /// 单格塑性凹陷量发生更新。
    DentChanged {
        /// 发生变化的局部格。
        cell: LocalCell,
        /// 新的量化塑性凹陷值。
        dent_q: i16,
    },
    /// 条带触发欧拉板屈曲失稳。
    StripBuckled {
        /// 失稳条带标识。
        strip_id: StripId,
        /// 折减后的临界屈曲承载力。
        critical_load: f32,
        /// 触发失稳的轴向压载。
        applied_load: f32,
    },
    /// 接缝累计损伤发生变化（尚未断开）。
    SeamDamaged {
        /// 接缝标识。
        seam_id: SeamId,
        /// 新的量化损伤值。
        damage_q: u16,
    },
    /// 接缝已完全断开。
    SeamSevered {
        /// 已断开的接缝标识。
        seam_id: SeamId,
    },
    /// 撕裂前沿在自动止裂或补丁锚点处被拦截。
    CrackArrested {
        /// 被拦截的接缝标识。
        seam_id: SeamId,
        /// 拦截该撕裂的锚点标识。
        anchor_id: AnchorId,
    },
    /// 闭合结构环断开后分离出独立碎片组件。
    FragmentDetached {
        /// 分离出的局部格集合（按字典序排列）。
        cells: Vec<LocalCell>,
    },
    /// 完成一次战地应急维修操作。
    FieldRepaired {
        /// 维修作用的格（敲击整形时为 `Some`）。
        target_cell: Option<LocalCell>,
        /// 维修作用的接缝（焊接或贴补丁时为 `Some`）。
        target_seam: Option<SeamId>,
    },
    /// 发生一次载具局部弹道命中。
    BallisticHit {
        /// 命中的局部格。
        cell: LocalCell,
        /// 是否跳弹。
        ricochet: bool,
        /// 是否击穿。
        penetrated: bool,
        /// 是否产生背面层裂。
        spalled: bool,
    },
}

/// 装甲配置、拓扑编译与编解码阶段返回的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArmorError {
    /// 参数或输入描述符不合法。
    InvalidInput(String),
    /// 输入包含重复的载具局部格子坐标。
    DuplicateCell(LocalCell),
    /// 载具格数超过配置上限。
    CellBudgetExceeded {
        /// 实际输入的格数。
        actual: usize,
        /// 允许的最大格数。
        limit: usize,
    },
    /// 下层物理材料描述符校验失败。
    Material(String),
    /// 二进制编解码遇到截断、非法数据或不支持的版本。
    Codec(String),
}

impl From<PhysicsError> for ArmorError {
    fn from(value: PhysicsError) -> Self {
        Self::Material(value.to_string())
    }
}

impl fmt::Display for ArmorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "装甲输入无效：{msg}"),
            Self::DuplicateCell(cell) => write!(f, "重复的载具局部格：{cell:?}"),
            Self::CellBudgetExceeded { actual, limit } => {
                write!(f, "载具格数 {actual} 超过上限 {limit}")
            }
            Self::Material(msg) => write!(f, "装甲材料参数错误：{msg}"),
            Self::Codec(msg) => write!(f, "装甲编解码错误：{msg}"),
        }
    }
}

impl std::error::Error for ArmorError {}
