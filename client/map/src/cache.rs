//! 已探索的列：玩家走过、加载过的地方都会留在地图上，离开后也不消失。

use crate::column::{Column, MapSource};
use std::collections::HashMap;

#[derive(Default)]
pub struct MapCache {
    cols: HashMap<(i32, i32), Column>,
    cursor: usize,
}

impl MapCache {
    pub fn get(&self, x: i32, z: i32) -> Option<Column> {
        self.cols.get(&(x, z)).copied()
    }

    pub fn len(&self) -> usize {
        self.cols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cols.is_empty()
    }

    pub fn clear(&mut self) {
        self.cols.clear();
        self.cursor = 0;
    }

    /// 以 `(cx, cz)` 为中心、半径 `radius` 的方形里，从游标处起刷新最多 `budget` 列。
    /// 反复调用会绕着整个方形一圈圈刷新，没加载的列保留旧记录。返回本次改动的列数。
    pub fn scan(
        &mut self,
        src: &dyn MapSource,
        center: (i32, i32),
        near_y: i32,
        radius: i32,
        budget: usize,
    ) -> usize {
        let side = (radius * 2 + 1) as usize;
        let total = side * side;
        let mut changed = 0;
        for _ in 0..budget.min(total) {
            let i = self.cursor % total;
            self.cursor = (self.cursor + 1) % total;
            let x = center.0 - radius + (i % side) as i32;
            let z = center.1 - radius + (i / side) as i32;
            if let Some(col) = src.column(x, z, near_y) {
                if self.cols.insert((x, z), col) != Some(col) {
                    changed += 1;
                }
            }
        }
        changed
    }
}
