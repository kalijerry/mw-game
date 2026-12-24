//! 按文字实际宽度排卡片和按钮：放不下的多占几列，免得说明被截掉。

/// 第几行、第几列、占几列。
pub(super) type Cell = (usize, usize, usize);

/// 把各占 `spans[i]` 列的格子依次排进 `cols` 列，返回每格位置与总行数。
pub(super) fn place(spans: impl IntoIterator<Item = usize>, cols: usize) -> (Vec<Cell>, usize) {
    let cols = cols.max(1);
    let (mut row, mut col) = (0, 0);
    let cells: Vec<Cell> = spans
        .into_iter()
        .map(|span| {
            let span = span.clamp(1, cols);
            if col + span > cols {
                row += 1;
                col = 0;
            }
            let cell = (row, col, span);
            col += span;
            cell
        })
        .collect();
    let rows = cells.last().map_or(0, |c| c.0 + 1);
    (cells, rows)
}

/// 放下 `need` 宽的文字至少要占几列。
pub(super) fn span_for(need: f32, width: f32, gap: f32, cols: usize) -> usize {
    let one = (width - gap * (cols - 1) as f32) / cols as f32;
    (1..cols)
        .find(|&n| need <= one * n as f32 + gap * (n - 1) as f32)
        .unwrap_or(cols.max(1))
}

/// 格子的左边和宽。
pub(super) fn span_x(cell: Cell, left: f32, width: f32, gap: f32, cols: usize) -> (f32, f32) {
    let one = (width - gap * (cols - 1) as f32) / cols as f32;
    let (_, col, span) = cell;
    let x = left + col as f32 * (one + gap);
    (x, one * span as f32 + gap * (span - 1) as f32)
}
