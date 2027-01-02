//! 载具的格子：增删、相连判定和质量分布。
use crate::cell::{Cell, Cell3, Part, DIRS};
use crate::dense::Dense;
use crate::mass_cache::{CargoMassDelta, MassCache};
use std::collections::BTreeMap;

/// 一套静止格子。遍历顺序固定，结果不随插入先后变化。
#[derive(Clone, Debug, Default)]
pub struct Grid {
    cells: BTreeMap<Cell3, Cell>,
    cargo: Vec<CargoMassDelta>,
    cache: MassCache,
}

impl PartialEq for Grid {
    fn eq(&self, other: &Self) -> bool {
        self.cells == other.cells && self.cargo == other.cargo
    }
}

/// 质量、质心和绕质心的转动惯量（对称矩阵：xx yy zz xy xz yz）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    /// 总质量。
    pub mass: f32,
    /// 质心，格子坐标。
    pub center: [f32; 3],
    /// 绕质心的惯量。
    pub inertia: [f32; 6],
}

/// 隔着一条棱的 12 个邻格。
const EDGES: [Cell3; 12] = [
    [1, 1, 0],
    [1, -1, 0],
    [-1, 1, 0],
    [-1, -1, 0],
    [1, 0, 1],
    [1, 0, -1],
    [-1, 0, 1],
    [-1, 0, -1],
    [0, 1, 1],
    [0, 1, -1],
    [0, -1, 1],
    [0, -1, -1],
];

fn cloth(g: &BTreeMap<Cell3, Cell>, at: Cell3) -> bool {
    g.get(&at).is_some_and(|c| c.part == Part::Envelope)
}

pub(crate) fn step(c: Cell3, d: Cell3) -> Cell3 {
    [c[0] + d[0], c[1] + d[1], c[2] + d[2]]
}

pub(crate) fn mid(c: Cell3) -> [f32; 3] {
    c.map(|v| v as f32 + 0.5)
}

impl Grid {
    /// 空格子。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 批量由格子集合构建，只在最后全量重算一次质量缓存，避免逐格插入触发多次全量重算。
    #[must_use]
    pub fn from_cells(iter: impl IntoIterator<Item = (Cell3, Cell)>) -> Self {
        let cells: BTreeMap<Cell3, Cell> = iter.into_iter().collect();
        let mut cache = MassCache::new();
        cache.rebuild(&cells, &[]);
        Self {
            cells,
            cargo: Vec::new(),
            cache,
        }
    }

    /// 轻蒙皮一共比钢板省下的质量。
    #[must_use]
    pub fn saved(&self) -> f32 {
        self.cells.values().map(|c| c.saved).sum()
    }

    /// 放一格，返回原来那一格（`O(1)` 增量更新质量缓存，到达阈值自动重校）。
    pub fn set(&mut self, at: Cell3, cell: Cell) -> Option<Cell> {
        let old = self.cells.insert(at, cell);
        self.cache.apply_cell(at, old.as_ref(), Some(&cell));
        if self.cache.needs_rebuild() {
            self.cache.rebuild(&self.cells, &self.cargo);
        }
        old
    }

    /// 拿走一格（`O(1)` 增量更新质量缓存，到达阈值自动重校）。
    pub fn remove(&mut self, at: Cell3) -> Option<Cell> {
        let old = self.cells.remove(&at);
        if old.is_some() {
            self.cache.apply_cell(at, old.as_ref(), None);
            if self.cache.needs_rebuild() {
                self.cache.rebuild(&self.cells, &self.cargo);
            }
        }
        old
    }

    /// 批量编辑多格：单格走增量更新，多格统一重算一次质量缓存。返回每格原来的内容供回滚。
    pub fn edit_many(&mut self, changes: &[(Cell3, Option<Cell>)]) -> Vec<(Cell3, Option<Cell>)> {
        if changes.len() == 1 {
            let (at, cell) = changes[0];
            return vec![(at, self.put(at, cell))];
        }
        let mut undo = Vec::with_capacity(changes.len());
        for &(at, cell) in changes {
            let old = match cell {
                Some(c) => self.cells.insert(at, c),
                None => self.cells.remove(&at),
            };
            undo.push((at, old));
        }
        self.cache.rebuild(&self.cells, &self.cargo);
        undo
    }

    /// 放上或拿走一格，返回原来那一格。
    pub(crate) fn put(&mut self, at: Cell3, cell: Option<Cell>) -> Option<Cell> {
        match cell {
            Some(c) => self.set(at, c),
            None => self.remove(at),
        }
    }

    /// 替换当前载具上的只读动态载货质量增量列表，并重算一次质量缓存。
    pub fn set_cargo(&mut self, deltas: Vec<CargoMassDelta>) {
        self.cargo = deltas;
        self.cache.rebuild(&self.cells, &self.cargo);
    }

    /// 当前附加的动态载货质量增量列表。
    #[must_use]
    pub fn cargo(&self) -> &[CargoMassDelta] {
        &self.cargo
    }

    /// 只读访问内部质量增量缓存。
    #[must_use]
    pub fn mass_cache(&self) -> &MassCache {
        &self.cache
    }

    /// 强制执行一次全量 `f64` 质量分布重校并返回快照。
    pub fn recompute_mass(&mut self) -> Option<Mass> {
        self.cache.rebuild(&self.cells, &self.cargo);
        self.cache.snapshot()
    }

    pub(crate) fn cells_map(&self) -> &BTreeMap<Cell3, Cell> {
        &self.cells
    }

    /// 有实心方块也有重量，撑得起一个刚体。
    pub(crate) fn is_body(&self) -> bool {
        self.iter().any(|(_, c)| c.solid) && self.mass().is_some()
    }

    /// 某格。
    #[must_use]
    pub fn get(&self, at: Cell3) -> Option<&Cell> {
        self.cells.get(&at)
    }

    /// 格数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// 是否一格也没有。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// 按坐标顺序遍历。
    pub fn iter(&self) -> impl Iterator<Item = (Cell3, &Cell)> {
        self.cells.iter().map(|(k, v)| (*k, v))
    }

    /// 包围盒：最小格和最大格（都包含在内）。空格子返回 `None`。
    #[must_use]
    pub fn bounds(&self) -> Option<(Cell3, Cell3)> {
        let first = *self.cells.keys().next()?;
        Some(self.cells.keys().fold((first, first), |(lo, hi), c| {
            (
                std::array::from_fn(|i| lo[i].min(c[i])),
                std::array::from_fn(|i| hi[i].max(c[i])),
            )
        }))
    }

    /// 质量分布（优先读取增量缓存）。空格子，或有哪一格/载货质量是负数、非有限数时返回 `None`。
    #[must_use]
    pub fn mass(&self) -> Option<Mass> {
        if self.cache.needs_rebuild() {
            let mut full = MassCache::new();
            full.rebuild(&self.cells, &self.cargo);
            return full.snapshot();
        }
        self.cache.snapshot()
    }

    /// 是否连成一整块，规则同 [`Grid::split`]。比拆开快得多，改一格后先问它。
    #[must_use]
    pub fn is_whole(&self) -> bool {
        let Some(dense) = Dense::new(self) else {
            return true;
        };
        let near = dense.strides();
        let edges = EDGES.map(|d| dense.stride(d));
        let mut seen = vec![false; dense.len()];
        let Some(first) = self.cells.keys().next().map(|&c| dense.slot(c)) else {
            return true;
        };
        seen[first] = true;
        let (mut todo, mut count) = (vec![first], 1);
        while let Some(i) = todo.pop() {
            let mut reach = |j: usize| {
                if !seen[j] {
                    seen[j] = true;
                    count += 1;
                    todo.push(j);
                }
            };
            for j in near.map(|d| i.wrapping_add_signed(d)) {
                if dense.full(j) {
                    reach(j);
                }
            }
            if dense.cloth(i) {
                for j in edges.map(|d| i.wrapping_add_signed(d)) {
                    if dense.cloth(j) {
                        reach(j);
                    }
                }
            }
        }
        count == self.len()
    }

    /// 按相连拆成几块：面贴着就算连着，气囊布之间棱贴着也算，斜着铺的气囊才不会散架。
    /// 最大的在前；一样大时按最小格坐标排。
    #[must_use]
    pub fn split(&self) -> Vec<Grid> {
        let mut left = self.cells.clone();
        let mut out: Vec<Grid> = Vec::new();
        while let Some((c, cell)) = left.pop_first() {
            let mut part = BTreeMap::from([(c, cell)]);
            let mut todo = vec![c];
            while let Some(c) = todo.pop() {
                for d in DIRS {
                    let n = step(c, d);
                    if let Some(cell) = left.remove(&n) {
                        part.insert(n, cell);
                        todo.push(n);
                    }
                }
                if !cloth(&part, c) {
                    continue;
                }
                for n in EDGES.map(|d| step(c, d)) {
                    if cloth(&left, n) {
                        if let Some(cell) = left.remove(&n) {
                            part.insert(n, cell);
                            todo.push(n);
                        }
                    }
                }
            }
            out.push(Grid::from_cells(part));
        }
        out.sort_by_key(|g| std::cmp::Reverse(g.len()));
        out
    }
}

impl FromIterator<(Cell3, Cell)> for Grid {
    fn from_iter<I: IntoIterator<Item = (Cell3, Cell)>>(iter: I) -> Self {
        Self::from_cells(iter)
    }
}
