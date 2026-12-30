//! 纯底座多尺寸墙面画作目录与选幅规则。
//!
//! 复用 `decor_props::HorizontalDir` 与 64 位 [`CellCoord`]，支持按墙面可用宽高自动选幅、
//! 指定画作校验与基于锚点及种子的确定性选画。

use mw_world::Coord;

use crate::decor_props::{CellCoord, HorizontalDir};

/// 单幅墙面画作规格条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaintingSpec {
    /// 画作稳定标识（自有独立命名）。
    pub id: &'static str,
    /// 画作中文标题。
    pub title: &'static str,
    /// 占墙宽度（格）。
    pub width: u8,
    /// 占墙高度（格）。
    pub height: u8,
}

impl PaintingSpec {
    /// 画作占用格数面积（`width * height`）。
    pub const fn area(self) -> u16 {
        (self.width as u16) * (self.height as u16)
    }

    /// 判断该画作是否能放入指定可用宽高内。
    pub const fn fits(self, wall_width: u8, wall_height: u8) -> bool {
        self.width <= wall_width && self.height <= wall_height
    }
}

/// 纯底座多尺寸墙面画作标准目录（涵盖 1×1 至 4×4 共 16 幅）。
pub const PAINTING_CATALOG: &[PaintingSpec] = &[
    PaintingSpec {
        id: "still_cup",
        title: "静物茶盏",
        width: 1,
        height: 1,
    },
    PaintingSpec {
        id: "dawn_peak",
        title: "晨曦山峰",
        width: 1,
        height: 1,
    },
    PaintingSpec {
        id: "harbor_lantern",
        title: "港湾灯火",
        width: 1,
        height: 1,
    },
    PaintingSpec {
        id: "moss_stone",
        title: "青苔石径",
        width: 1,
        height: 1,
    },
    PaintingSpec {
        id: "amber_leaf",
        title: "琥珀落叶",
        width: 1,
        height: 1,
    },
    PaintingSpec {
        id: "pine_gorge",
        title: "松谷幽径",
        width: 1,
        height: 2,
    },
    PaintingSpec {
        id: "tower_watch",
        title: "钟楼远眺",
        width: 1,
        height: 2,
    },
    PaintingSpec {
        id: "river_bridge",
        title: "溪桥暮色",
        width: 2,
        height: 1,
    },
    PaintingSpec {
        id: "wheat_breeze",
        title: "麦浪清风",
        width: 2,
        height: 1,
    },
    PaintingSpec {
        id: "moon_courtyard",
        title: "月下庭院",
        width: 2,
        height: 2,
    },
    PaintingSpec {
        id: "forge_hearth",
        title: "炉火工坊",
        width: 2,
        height: 2,
    },
    PaintingSpec {
        id: "coral_cove",
        title: "珊瑚海湾",
        width: 2,
        height: 2,
    },
    PaintingSpec {
        id: "star_observatory",
        title: "星穹观象",
        width: 3,
        height: 3,
    },
    PaintingSpec {
        id: "valley_panorama",
        title: "山谷长卷",
        width: 4,
        height: 2,
    },
    PaintingSpec {
        id: "cloud_citadel",
        title: "云海城垣",
        width: 4,
        height: 3,
    },
    PaintingSpec {
        id: "four_seasons",
        title: "四季绘卷",
        width: 4,
        height: 4,
    },
];

/// 画作选幅与放置错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaintingError {
    /// 目录中不存在指定画作标识。
    UnknownVariant(String),
    /// 指定画作超出当前墙面可用尺寸。
    DoesNotFit {
        /// 画作标识。
        id: &'static str,
        /// 画作宽度。
        width: u8,
        /// 画作高度。
        height: u8,
        /// 墙面可用宽度。
        wall_width: u8,
        /// 墙面可用高度。
        wall_height: u8,
    },
    /// 当前墙面空间过小，没有任何画作可放下。
    NoFittingVariant {
        /// 墙面可用宽度。
        wall_width: u8,
        /// 墙面可用高度。
        wall_height: u8,
    },
}

/// 墙面画作放置结果（记录稳定标识、尺寸、4 向贴附朝向与 64 位锚点坐标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaintingPlacement {
    /// 选中画作规格。
    pub spec: PaintingSpec,
    /// 画作正面朝向（垂直于所贴附的墙面）。
    pub facing: HorizontalDir,
    /// 左下角锚点世界坐标。
    pub anchor: CellCoord,
}

impl PaintingPlacement {
    /// 计算该画作在墙面平面内占据的全部 64 位格子坐标。
    ///
    /// 以 `anchor` 为左下角，沿观看者右侧水平展开 `width` 格，向上展开 `height` 格。
    pub fn occupied_cells(&self) -> Vec<CellCoord> {
        let (rx, _, rz) = right_step(self.facing);
        let mut cells = Vec::with_capacity(usize::from(self.spec.area()));
        for dy in 0..Coord::from(self.spec.height) {
            for dx in 0..Coord::from(self.spec.width) {
                cells.push((
                    self.anchor.0 + rx * dx,
                    self.anchor.1 + dy,
                    self.anchor.2 + rz * dx,
                ));
            }
        }
        cells
    }
}

/// 返回面向 `facing` 观看画作时的右侧单位水平步进向量。
pub const fn right_step(facing: HorizontalDir) -> CellCoord {
    match facing {
        HorizontalDir::North => (-1, 0, 0),
        HorizontalDir::South => (1, 0, 0),
        HorizontalDir::East => (0, 0, -1),
        HorizontalDir::West => (0, 0, 1),
    }
}

/// 按标识在 [`PAINTING_CATALOG`] 中查找画作规格。
pub fn find_painting(id: &str) -> Option<&'static PaintingSpec> {
    PAINTING_CATALOG.iter().find(|spec| spec.id == id)
}

/// 返回所有能放入 `(wall_width, wall_height)` 墙面区域的画作。
pub fn variants_fitting(wall_width: u8, wall_height: u8) -> Vec<&'static PaintingSpec> {
    PAINTING_CATALOG
        .iter()
        .filter(|spec| spec.fits(wall_width, wall_height))
        .collect()
}

/// 返回所有能放入 `(wall_width, wall_height)` 且面积最大的候选画作（保持目录顺序）。
pub fn best_fit_variants(wall_width: u8, wall_height: u8) -> Vec<&'static PaintingSpec> {
    let fitting = variants_fitting(wall_width, wall_height);
    let Some(max_area) = fitting.iter().map(|spec| spec.area()).max() else {
        return Vec::new();
    };
    fitting
        .into_iter()
        .filter(|spec| spec.area() == max_area)
        .collect()
}

/// 为指定墙面区域与 4 向贴附位置选择画作。
///
/// - `preferred_id` 为 `Some(id)` 时校验存在性与尺寸是否适配；
/// - 为 `None` 时在最大可用面积候选中按 `anchor`、`facing` 与 `seed` 确定性选画。
pub fn select_painting(
    anchor: CellCoord,
    facing: HorizontalDir,
    wall_width: u8,
    wall_height: u8,
    preferred_id: Option<&str>,
    seed: u64,
) -> Result<PaintingPlacement, PaintingError> {
    let spec = if let Some(id) = preferred_id {
        let Some(found) = find_painting(id) else {
            return Err(PaintingError::UnknownVariant(id.to_string()));
        };
        if !found.fits(wall_width, wall_height) {
            return Err(PaintingError::DoesNotFit {
                id: found.id,
                width: found.width,
                height: found.height,
                wall_width,
                wall_height,
            });
        }
        *found
    } else {
        let candidates = best_fit_variants(wall_width, wall_height);
        if candidates.is_empty() {
            return Err(PaintingError::NoFittingVariant {
                wall_width,
                wall_height,
            });
        }
        let hash = deterministic_hash(anchor, facing, seed);
        *candidates[(hash as usize) % candidates.len()]
    };

    Ok(PaintingPlacement {
        spec,
        facing,
        anchor,
    })
}

fn deterministic_hash(anchor: CellCoord, facing: HorizontalDir, seed: u64) -> u64 {
    let facing_code = match facing {
        HorizontalDir::North => 1u64,
        HorizontalDir::South => 2u64,
        HorizontalDir::East => 3u64,
        HorizontalDir::West => 4u64,
    };
    let mut z = seed
        ^ (anchor.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (anchor.1 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (anchor.2 as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ facing_code.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
