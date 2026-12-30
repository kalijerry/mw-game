//! 物品展示框与发光展示框规则：6 面贴附、8 档旋转、隐形选项与 1–8 比较器。

use mw_world::Coord;

/// 展示框 8 档旋转步数（比较器输出 `1..=8`）。
pub const FRAME_ROTATION_STEPS: u8 = 8;

/// 展示框 6 面贴附朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameFacing {
    /// 朝下。
    Down,
    /// 朝上。
    Up,
    /// 朝北（-Z）。
    North,
    /// 朝南（+Z）。
    South,
    /// 朝西（-X）。
    West,
    /// 朝东（+X）。
    East,
}

impl FrameFacing {
    /// 全部 6 个贴附方向。
    pub const ALL: [Self; 6] = [
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
        Self::West,
        Self::East,
    ];

    /// 返回指向框外的 64 位单位法向 `(dx, dy, dz)`。
    pub const fn normal(self) -> (Coord, Coord, Coord) {
        match self {
            Self::Down => (0, -1, 0),
            Self::Up => (0, 1, 0),
            Self::North => (0, 0, -1),
            Self::South => (0, 0, 1),
            Self::West => (-1, 0, 0),
            Self::East => (1, 0, 0),
        }
    }
}

/// 展示框类型：普通或自发光。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameKind {
    /// 普通展示框。
    Standard,
    /// 发光展示框。
    Luminous,
}

/// 物品展示框与发光展示框（6 面贴附、8 档旋转、隐形选项与 1–8 比较器）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayFrame {
    /// 展示框类型。
    pub kind: FrameKind,
    /// 贴附朝向。
    pub facing: FrameFacing,
    item_key: Option<String>,
    rotation: u8,
    invisible: bool,
}

impl DisplayFrame {
    /// 创建空展示框，默认可见、旋转档位 0。
    pub fn new(kind: FrameKind, facing: FrameFacing) -> Self {
        Self {
            kind,
            facing,
            item_key: None,
            rotation: 0,
            invisible: false,
        }
    }
    /// 是否为发光展示框。
    pub fn is_luminous(&self) -> bool {
        matches!(self.kind, FrameKind::Luminous)
    }
    /// 是否设为隐形框体。
    pub fn is_invisible(&self) -> bool {
        self.invisible
    }
    /// 设置隐形框体选项。
    pub fn set_invisible(&mut self, invisible: bool) {
        self.invisible = invisible;
    }
    /// 读取框内物品键名。
    pub fn item(&self) -> Option<&str> {
        self.item_key.as_deref()
    }
    /// 当前旋转档位（`0..=7`）。
    pub fn rotation(&self) -> u8 {
        self.rotation
    }
    /// 放入或替换物品并返回旧物；空框放物时旋转归零。
    pub fn place_item(&mut self, item_key: impl Into<String>) -> Option<String> {
        let prev = self.item_key.replace(item_key.into());
        if prev.is_none() {
            self.rotation = 0;
        }
        prev
    }
    /// 取走物品并复位旋转档位。
    pub fn take_item(&mut self) -> Option<String> {
        self.rotation = 0;
        self.item_key.take()
    }
    /// 顺时针旋转 1 档（8 档循环）；空框返回 `None`。
    pub fn rotate(&mut self) -> Option<u8> {
        self.item_key.as_ref()?;
        self.rotation = (self.rotation + 1) % FRAME_ROTATION_STEPS;
        Some(self.rotation)
    }
    /// 比较器输出：空框 `0`，有物按旋转输出 `1..=8`。
    pub fn comparator_signal(&self) -> u8 {
        if self.item_key.is_some() {
            self.rotation + 1
        } else {
            0
        }
    }
}
