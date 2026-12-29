//! 结构方块规则与 64 位 [`Coord`] 旋转/镜像变换。
//!
//! 本模块仅提供纯内存数据结构与确定性坐标变换，不做任何文件系统 I/O。

use mw_coord::Coord;
use std::fmt;

/// 结构完整性万分比上限（`10000` = 100%）。
pub const MAX_INTEGRITY_BP: u16 = 10_000;

/// 结构方块工作模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StructureMode {
    /// 保存区域内方块到命名结构。
    #[default]
    Save,
    /// 将命名结构加载到目标位置。
    Load,
    /// 标记对角区域边界。
    Corner,
    /// 存放自定义元数据标记。
    Data,
}

impl StructureMode {
    /// 全部四种模式（固定顺序）。
    pub const ALL: [Self; 4] = [Self::Save, Self::Load, Self::Corner, Self::Data];

    /// 规范名称。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::Load => "load",
            Self::Corner => "corner",
            Self::Data => "data",
        }
    }

    /// 切换至下一模式（循环）。
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Save => Self::Load,
            Self::Load => Self::Corner,
            Self::Corner => Self::Data,
            Self::Data => Self::Save,
        }
    }
}

/// 绕 Y 轴的 90° 离散旋转。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StructureRotation {
    /// 不旋转（0°）。
    #[default]
    None,
    /// 顺时针 90°。
    Cw90,
    /// 顺时针 180°。
    Cw180,
    /// 逆时针 90°（等价于顺时针 270°）。
    Ccw90,
}

impl StructureRotation {
    /// 全部旋转档位（固定顺序）。
    pub const ALL: [Self; 4] = [Self::None, Self::Cw90, Self::Cw180, Self::Ccw90];

    /// 顺时针再旋转 90°。
    #[must_use]
    pub const fn rotate_cw(self) -> Self {
        match self {
            Self::None => Self::Cw90,
            Self::Cw90 => Self::Cw180,
            Self::Cw180 => Self::Ccw90,
            Self::Ccw90 => Self::None,
        }
    }

    /// 变换后的包围盒尺寸（90°/270° 交换 X 与 Z）。
    #[must_use]
    pub const fn transformed_size(self, size: [Coord; 3]) -> [Coord; 3] {
        match self {
            Self::None | Self::Cw180 => size,
            Self::Cw90 | Self::Ccw90 => [size[2], size[1], size[0]],
        }
    }
}

/// 结构水平镜像模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StructureMirror {
    /// 不镜像。
    #[default]
    None,
    /// 左右镜像（翻转 X 轴）。
    LeftRight,
    /// 前后镜像（翻转 Z 轴）。
    FrontBack,
}

impl StructureMirror {
    /// 全部镜像档位（固定顺序）。
    pub const ALL: [Self; 3] = [Self::None, Self::LeftRight, Self::FrontBack];
}

/// 结构方块参数校验或变换错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StructureError {
    /// 结构尺寸存在负值。
    NegativeSize([Coord; 3]),
    /// 局部坐标超出 `[0, size)` 包围盒。
    LocalOutOfBounds {
        /// 越界坐标。
        pos: [Coord; 3],
        /// 包围盒尺寸。
        size: [Coord; 3],
    },
    /// 64 位世界坐标计算溢出。
    CoordOverflow,
}

impl fmt::Display for StructureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeSize(s) => write!(f, "structure size cannot be negative: {s:?}"),
            Self::LocalOutOfBounds { pos, size } => {
                write!(f, "local coord {pos:?} out of bounds for size {size:?}")
            }
            Self::CoordOverflow => write!(f, "64-bit world coordinate overflow"),
        }
    }
}

impl std::error::Error for StructureError {}

/// 将 `[0, size)` 内的局部格子坐标先镜像再旋转，结果保持在旋转后包围盒内。
///
/// 采用右手系水平面旋转约定：`Cw90` 将 `(x, z)` 映射为 `(size_z - 1 - z, x)`。
pub fn transform_local_coord(
    pos: [Coord; 3],
    size: [Coord; 3],
    rotation: StructureRotation,
    mirror: StructureMirror,
) -> Result<[Coord; 3], StructureError> {
    if size[0] < 0 || size[1] < 0 || size[2] < 0 {
        return Err(StructureError::NegativeSize(size));
    }
    if pos[0] < 0
        || pos[0] >= size[0]
        || pos[1] < 0
        || pos[1] >= size[1]
        || pos[2] < 0
        || pos[2] >= size[2]
    {
        return Err(StructureError::LocalOutOfBounds { pos, size });
    }
    let max_x = size[0] - 1;
    let max_z = size[2] - 1;
    let (mx, mz) = match mirror {
        StructureMirror::None => (pos[0], pos[2]),
        StructureMirror::LeftRight => (max_x - pos[0], pos[2]),
        StructureMirror::FrontBack => (pos[0], max_z - pos[2]),
    };
    let (rx, rz) = match rotation {
        StructureRotation::None => (mx, mz),
        StructureRotation::Cw90 => (max_z - mz, mx),
        StructureRotation::Cw180 => (max_x - mx, max_z - mz),
        StructureRotation::Ccw90 => (mz, max_x - mx),
    };
    Ok([rx, pos[1], rz])
}

/// 将无界相对偏移先镜像再旋转（适用于结构锚点相对向量）。
#[must_use]
pub fn transform_offset(
    offset: [Coord; 3],
    rotation: StructureRotation,
    mirror: StructureMirror,
) -> Option<[Coord; 3]> {
    let (mx, mz) = match mirror {
        StructureMirror::None => (offset[0], offset[2]),
        StructureMirror::LeftRight => (offset[0].checked_neg()?, offset[2]),
        StructureMirror::FrontBack => (offset[0], offset[2].checked_neg()?),
    };
    let (rx, rz) = match rotation {
        StructureRotation::None => (mx, mz),
        StructureRotation::Cw90 => (mz.checked_neg()?, mx),
        StructureRotation::Cw180 => (mx.checked_neg()?, mz.checked_neg()?),
        StructureRotation::Ccw90 => (mz, mx.checked_neg()?),
    };
    Some([rx, offset[1], rz])
}

/// 结构方块完整配置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructureBlockConfig {
    /// 结构名称。
    pub name: String,
    /// 当前工作模式。
    pub mode: StructureMode,
    /// 相对结构方块自身的 64 位格子偏移。
    pub offset: [Coord; 3],
    /// 结构包围盒尺寸 `[sx, sy, sz]`（各轴非负）。
    pub size: [Coord; 3],
    /// 加载时的 90° 离散旋转。
    pub rotation: StructureRotation,
    /// 加载时的水平镜像。
    pub mirror: StructureMirror,
    /// 完整性万分比，始终钳制在 `0..=10000`。
    pub integrity_bp: u16,
    /// 确定性筛选种子。
    pub seed: u64,
    /// 数据模式下的附加元数据文本。
    pub metadata: String,
    /// 是否包含实体。
    pub include_entities: bool,
    /// 是否显示边界框。
    pub show_bounding_box: bool,
}

impl Default for StructureBlockConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            mode: StructureMode::Save,
            offset: [0, 0, 0],
            size: [0, 0, 0],
            rotation: StructureRotation::None,
            mirror: StructureMirror::None,
            integrity_bp: MAX_INTEGRITY_BP,
            seed: 0,
            metadata: String::new(),
            include_entities: false,
            show_bounding_box: true,
        }
    }
}

impl StructureBlockConfig {
    /// 设置完整性万分比并钳制到 `0..=10000`。
    pub fn set_integrity_bp(&mut self, value: u16) {
        self.integrity_bp = value.min(MAX_INTEGRITY_BP);
    }

    /// 校验配置尺寸是否合法。
    pub fn validate(&self) -> Result<(), StructureError> {
        if self.size[0] < 0 || self.size[1] < 0 || self.size[2] < 0 {
            return Err(StructureError::NegativeSize(self.size));
        }
        Ok(())
    }

    /// 将局部坐标按当前配置映射为 64 位世界坐标（使用受检加法防溢出）。
    pub fn resolve_world_coord(
        &self,
        origin: [Coord; 3],
        local: [Coord; 3],
    ) -> Result<[Coord; 3], StructureError> {
        let rotated = transform_local_coord(local, self.size, self.rotation, self.mirror)?;
        let x = origin[0]
            .checked_add(self.offset[0])
            .and_then(|v| v.checked_add(rotated[0]))
            .ok_or(StructureError::CoordOverflow)?;
        let y = origin[1]
            .checked_add(self.offset[1])
            .and_then(|v| v.checked_add(rotated[1]))
            .ok_or(StructureError::CoordOverflow)?;
        let z = origin[2]
            .checked_add(self.offset[2])
            .and_then(|v| v.checked_add(rotated[2]))
            .ok_or(StructureError::CoordOverflow)?;
        Ok([x, y, z])
    }

    /// 根据给定确定性哈希值与 `integrity_bp` 判断某一方块是否保留。
    #[must_use]
    pub fn should_keep_block(&self, sample_hash: u64) -> bool {
        let bp = self.integrity_bp.min(MAX_INTEGRITY_BP);
        if bp == 0 {
            return false;
        }
        if bp == MAX_INTEGRITY_BP {
            return true;
        }
        sample_hash % u64::from(MAX_INTEGRITY_BP) < u64::from(bp)
    }
}
