//! 光照的常驻表示：按行去重。大片全黑或满天光的区域整行相同，只存一份。

use std::ops::Index;

use crate::coords::CHUNK_VOLUME;
use crate::rows::{dedupe, RowIndex, ROW, ROWS};

/// 一个区块的光照，每格一字节：高四位天光，低四位方块光，下标同 [`crate::LocalPos::index`]。
///
/// 只读。写入时用整块的 [`crate::LightData`] 重新构造。相同内容的表示唯一，可以直接比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LightRows {
    /// 各行用的是 `rows` 里的哪一份。所有行都相同时为 `None`。
    index: Option<Box<RowIndex>>,
    /// 不重复的行，按首次出现的顺序。
    rows: Box<[[u8; ROW]]>,
}

impl LightRows {
    /// 从逐格数据构造。
    pub fn new(cells: &[u8; CHUNK_VOLUME]) -> Self {
        let (index, unique) = dedupe(|r| {
            let row: [u8; ROW] = cells[r * ROW..][..ROW].try_into().expect("一行 16 格");
            u128::from_le_bytes(row)
        });
        Self {
            index: (unique.len() > 1).then(|| Box::new(index)),
            rows: unique.into_iter().map(u128::to_le_bytes).collect(),
        }
    }

    /// 第 `r` 行（`y * 16 + z`）的 16 格，按 x 升序。
    #[inline]
    pub fn row(&self, r: usize) -> &[u8; ROW] {
        match &self.index {
            Some(index) => &self.rows[index[r] as usize],
            None => &self.rows[0],
        }
    }

    /// 按线性下标顺序给出全部格子。
    pub fn iter(&self) -> impl Iterator<Item = &u8> + '_ {
        (0..ROWS).flat_map(|r| self.row(r))
    }

    /// 每格都恰好是这个光照字节。多种行必有差异，单行也可能沿 x 变化。
    pub(crate) fn filled_with(&self, value: u8) -> bool {
        self.index.is_none() && self.rows[0] == [value; ROW]
    }

    /// 方块光占每格的低四位。每种行至少出现一次，整块判定只需检查各行一次。
    pub(crate) fn has_block_light(&self) -> bool {
        const MASK: u128 = u128::from_ne_bytes([15; ROW]);
        self.rows
            .iter()
            .any(|row| u128::from_ne_bytes(*row) & MASK != 0)
    }

    /// 堆上占用的字节数，供监控使用。
    pub fn heap_bytes(&self) -> usize {
        self.index.as_ref().map_or(0, |i| i.len()) + self.rows.len() * ROW
    }
}

impl Index<usize> for LightRows {
    type Output = u8;

    /// 线性下标 `i` 的光照字节。
    #[inline]
    fn index(&self, i: usize) -> &u8 {
        &self.row(i / ROW)[i % ROW]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compare(cells: &[u8; CHUNK_VOLUME]) {
        let rows = LightRows::new(cells);
        for value in [0, 0xF0, 0x07, 0xFF] {
            assert_eq!(rows.filled_with(value), cells.iter().all(|&v| v == value));
        }
        assert_eq!(rows.has_block_light(), cells.iter().any(|&v| v & 15 != 0));
    }

    #[test]
    fn uniform_and_repeated_rows_match_the_uncompressed_cells() {
        for level in [0, 0xF0, 0x07, 0xFF] {
            let mut cells = [level; CHUNK_VOLUME];
            compare(&cells);
            // 只有一种行，但这一行里有两种亮度。
            for row in cells.chunks_exact_mut(ROW) {
                row[ROW - 1] ^= 0x10;
            }
            compare(&cells);
            cells[CHUNK_VOLUME - 1] ^= 1;
            compare(&cells);
        }
    }

    #[test]
    fn every_row_can_be_distinct_and_only_the_last_cell_lit() {
        let mut cells = [0; CHUNK_VOLUME];
        for (r, row) in cells.chunks_exact_mut(ROW).enumerate() {
            row[0] = (r as u8) << 4;
            row[1] = (r as u8) & 0xF0;
        }
        compare(&cells);
        cells[CHUNK_VOLUME - 1] = 0xF1;
        compare(&cells);
    }
}
