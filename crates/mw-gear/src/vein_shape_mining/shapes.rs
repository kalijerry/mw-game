//! 形状掘进模式与 64 位坐标生成：1×1、3×3 墙面、1×2 隧道与阶梯下挖。

use mw_coord::Coord;

/// 三维世界格坐标（64 位 `Coord`）。
pub type Cell = [Coord; 3];

/// 默认阶梯下挖步数。
pub const DEFAULT_STAIR_STEPS: usize = 3;

/// 挖掘朝向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Facing {
    /// `+X` 方向。
    PosX,
    /// `-X` 方向。
    NegX,
    /// `+Y` 方向（向上）。
    PosY,
    /// `-Y` 方向（向下）。
    NegY,
    /// `+Z` 方向。
    PosZ,
    /// `-Z` 方向。
    NegZ,
}

impl Facing {
    /// 朝向的单位步长。
    pub fn step(self) -> Cell {
        match self {
            Facing::PosX => [1, 0, 0],
            Facing::NegX => [-1, 0, 0],
            Facing::PosY => [0, 1, 0],
            Facing::NegY => [0, -1, 0],
            Facing::PosZ => [0, 0, 1],
            Facing::NegZ => [0, 0, -1],
        }
    }

    /// 是否为水平朝向。
    pub fn is_horizontal(self) -> bool {
        matches!(
            self,
            Facing::PosX | Facing::NegX | Facing::PosZ | Facing::NegZ
        )
    }

    /// 垂直于朝向的墙面正交基 `(u, v)`。
    pub fn plane_axes(self) -> (Cell, Cell) {
        match self {
            Facing::PosX | Facing::NegX => ([0, 0, 1], [0, 1, 0]),
            Facing::PosZ | Facing::NegZ => ([1, 0, 0], [0, 1, 0]),
            Facing::PosY | Facing::NegY => ([1, 0, 0], [0, 0, 1]),
        }
    }
}

/// 形状掘进模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapeMode {
    /// `1×1` 单格挖掘。
    Single,
    /// `3×3` 墙面（围绕起点垂直于朝向展开）。
    Wall3x3,
    /// `1×2` 隧道（水平朝向为起点与其正上方格）。
    Tunnel1x2,
    /// 阶梯下挖（沿水平朝向前进并逐级下降）。
    StairDown,
}

pub(crate) fn add_scaled(base: Cell, dir: Cell, scale: Coord) -> Option<Cell> {
    Some([
        base[0].checked_add(dir[0].checked_mul(scale)?)?,
        base[1].checked_add(dir[1].checked_mul(scale)?)?,
        base[2].checked_add(dir[2].checked_mul(scale)?)?,
    ])
}

/// 生成阶梯下挖的 64 位坐标列表，`steps` 为向前并向下的阶梯级数。
/// 若朝向为垂直方向，则退化为沿 `+X` 方向下挖阶梯。
pub fn stair_down_cells(origin: Cell, facing: Facing, steps: usize) -> Vec<Cell> {
    let forward = if facing.is_horizontal() {
        facing.step()
    } else {
        Facing::PosX.step()
    };
    let mut out = Vec::with_capacity(steps.saturating_mul(2));
    for k in 0..steps {
        let kc = k as Coord;
        if let Some(low) =
            add_scaled(origin, forward, kc).and_then(|c| add_scaled(c, [0, -1, 0], kc))
        {
            out.push(low);
            if let Some(head) = add_scaled(low, [0, 1, 0], 1) {
                out.push(head);
            }
        }
    }
    out
}

/// 按形状模式与朝向生成候选 64 位坐标列表（不含重复项，越界格自动丢弃）。
pub fn shape_cells(origin: Cell, facing: Facing, mode: ShapeMode) -> Vec<Cell> {
    match mode {
        ShapeMode::Single => vec![origin],
        ShapeMode::Wall3x3 => {
            let (u, v) = facing.plane_axes();
            let mut out = Vec::with_capacity(9);
            out.push(origin);
            for dv in -1..=1 {
                for du in -1..=1 {
                    if du == 0 && dv == 0 {
                        continue;
                    }
                    if let Some(c) = add_scaled(origin, u, du).and_then(|c| add_scaled(c, v, dv)) {
                        out.push(c);
                    }
                }
            }
            out
        }
        ShapeMode::Tunnel1x2 => {
            let second = if facing.is_horizontal() {
                [0, 1, 0]
            } else {
                [1, 0, 0]
            };
            let mut out = vec![origin];
            if let Some(c) = add_scaled(origin, second, 1) {
                out.push(c);
            }
            out
        }
        ShapeMode::StairDown => stair_down_cells(origin, facing, DEFAULT_STAIR_STEPS),
    }
}
