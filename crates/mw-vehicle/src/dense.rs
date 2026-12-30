//! 格子按包围盒铺开成数组，整辆扫一遍时查邻格不用逐格翻有序表。
use crate::cell::{Cell, Cell3, Part, DIRS};
use crate::grid::Grid;

/// 有方块。
const FULL: u8 = 1;
/// 挡水、参与碰撞。
const SOLID: u8 = 2;
/// 气囊布。
const CLOTH: u8 = 4;
/// 水密（实心且参与舱室/船壳封闭判定）。
const WATERTIGHT: u8 = 8;

fn kind(cell: &Cell) -> u8 {
    let mut flags = FULL;
    if cell.solid {
        flags |= SOLID;
        if cell.watertight {
            flags |= WATERTIGHT;
        }
    }
    if cell.part == Part::Envelope {
        flags |= CLOTH;
    }
    flags
}

/// 包围盒外面留了一圈空格，所以有方块的格子往任何方向走一步都还在数组里。
pub(crate) struct Dense {
    lo: Cell3,
    size: [usize; 3],
    cells: Vec<u8>,
}

impl Dense {
    /// 空格子返回 `None`。
    pub fn new(grid: &Grid) -> Option<Self> {
        let (lo, hi) = grid.bounds()?;
        let size: [usize; 3] = std::array::from_fn(|i| (hi[i] - lo[i] + 3) as usize);
        let mut d = Self {
            lo: lo.map(|v| v - 1),
            size,
            cells: vec![0; size.iter().product()],
        };
        for (c, cell) in grid.iter() {
            let i = d.slot(c);
            d.cells[i] = kind(cell);
        }
        Some(d)
    }

    /// 已确认包围盒不变的单格编辑，只改对应的标记。其余情况重新铺开并比较。
    pub fn refresh(
        previous: &mut Option<Self>,
        grid: &Grid,
        single: Option<Cell3>,
    ) -> Option<(Self, Option<Vec<Cell3>>)> {
        if let (Some(dense), Some(at)) = (previous.as_mut(), single) {
            let (lo, hi) = dense.bounds();
            if (0..3).all(|i| lo[i] <= at[i] && at[i] <= hi[i]) {
                let slot = dense.slot(at);
                let now = grid.get(at).map_or(0, kind);
                let was = std::mem::replace(&mut dense.cells[slot], now);
                let changed = (was != now).then_some(at).into_iter().collect();
                return previous.take().map(|dense| (dense, Some(changed)));
            }
        }
        let dense = Self::new(grid)?;
        let changed = previous.as_ref().map(|old| dense.changed(old));
        Some((dense, changed))
    }

    /// 和 `old` 相比内容变了的格子，两边包围盒可以不同。
    fn changed(&self, old: &Dense) -> Vec<Cell3> {
        if self.lo == old.lo && self.size == old.size {
            let pairs = self.cells.iter().zip(&old.cells).enumerate();
            return pairs
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| self.at(i))
                .collect();
        }
        let kind = |d: &Dense, c| if d.inside(c) { d.cells[d.slot(c)] } else { 0 };
        let new = (0..self.len()).filter(|&i| self.cells[i] != 0);
        let mut out: Vec<Cell3> = new
            .map(|i| self.at(i))
            .filter(|&c| kind(self, c) != kind(old, c))
            .collect();
        let gone = (0..old.len()).filter(|&i| old.cells[i] != 0);
        out.extend(gone.map(|i| old.at(i)).filter(|&c| kind(self, c) == 0));
        out
    }

    /// 竖直方向多少层。
    pub fn height(&self) -> usize {
        self.size[1]
    }

    /// 数组多长。
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// 往 `d` 走一步，序号差多少。`d` 的各分量在 -1 到 1 之间。
    pub fn stride(&self, d: Cell3) -> isize {
        let [_, y, z] = self.size.map(|v| v as isize);
        (d[0] as isize * y + d[1] as isize) * z + d[2] as isize
    }

    /// 六个朝向各自的序号差，顺序与 [`DIRS`] 一致。
    pub fn strides(&self) -> [isize; 6] {
        DIRS.map(|d| self.stride(d))
    }

    /// 数组里的格子的序号。
    pub fn slot(&self, c: Cell3) -> usize {
        let v: [usize; 3] = std::array::from_fn(|i| (c[i] - self.lo[i]) as usize);
        (v[0] * self.size[1] + v[1]) * self.size[2] + v[2]
    }

    /// 数组中格子所在的层（从最下面的留边开始算）。
    pub fn layer(&self, i: usize) -> usize {
        i / self.size[2] % self.size[1]
    }

    /// 数组中格子的原包围盒，两端都包含。
    pub fn bounds(&self) -> (Cell3, Cell3) {
        (
            self.lo.map(|v| v + 1),
            std::array::from_fn(|i| self.lo[i] + self.size[i] as i32 - 2),
        )
    }

    /// 按六向返回相邻序号，出界一侧使用 `self.len()`。
    pub fn neighbors(&self, i: usize) -> [usize; 6] {
        let [_, height, width] = self.size;
        let slab = height * width;
        let z = i % width;
        let y = self.layer(i);
        let end = self.len();
        [
            if i + slab < end { i + slab } else { end },
            if i >= slab { i - slab } else { end },
            if y + 1 < height { i + width } else { end },
            if y > 0 { i - width } else { end },
            if z + 1 < width { i + 1 } else { end },
            if z > 0 { i - 1 } else { end },
        ]
    }

    /// 序号对应的格子。
    pub fn at(&self, i: usize) -> Cell3 {
        let (r, z) = (i / self.size[2], i % self.size[2]);
        let v = [r / self.size[1], r % self.size[1], z];
        std::array::from_fn(|k| v[k] as i32 + self.lo[k])
    }

    /// 这一格在不在数组里。
    pub fn inside(&self, c: Cell3) -> bool {
        (0..3).all(|i| c[i] >= self.lo[i] && ((c[i] - self.lo[i]) as usize) < self.size[i])
    }

    pub fn full(&self, i: usize) -> bool {
        self.cells[i] & FULL != 0
    }

    pub fn solid(&self, i: usize) -> bool {
        self.cells[i] & SOLID != 0
    }

    pub fn watertight(&self, i: usize) -> bool {
        self.cells[i] & WATERTIGHT != 0
    }

    pub fn cloth(&self, i: usize) -> bool {
        self.cells[i] & CLOTH != 0
    }
}
