//! 一排机器沿 x 轴怎么排开。

/// 主线各级主格的东西位置：西头在原点，相邻两台至少隔 `gap - 1` 节管。
pub(super) fn spread(shapes: &[Vec<[i32; 3]>], gap: i32) -> Vec<i32> {
    let mut west = 0;
    let mut out = Vec::new();
    for (i, cells) in shapes.iter().enumerate() {
        let xs = cells.iter().map(|c| c[0]);
        let (min, max) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
        let x = if i == 0 { 0 } else { west - min };
        out.push(x);
        west = x + max + gap;
    }
    out
}

/// 给每条支线排出各级的东西位置，末级正对着主线第 `join` 级。`spans` 是（接入级、级数、东侧留宽），
/// 按接入级从西到东。和前一条支线挨着时，把这一级起的主线整段往东挪。
pub(super) fn make_room(xs: &mut [i32], spans: &[(usize, usize, i32)], gap: i32) -> Vec<Vec<i32>> {
    let mut taken: Option<i32> = None;
    let mut rows = Vec::new();
    for &(join, len, right) in spans {
        let reach = gap * (len as i32 - 1);
        let short = taken.map_or(0, |end| end + gap - (xs[join] - reach));
        xs[join..].iter_mut().for_each(|x| *x += short.max(0));
        let first = xs[join] - reach;
        rows.push((0..len as i32).map(|i| first + gap * i).collect());
        taken = Some(xs[join] + right);
    }
    rows
}

/// 支线整机要多让出的位置：最宽那台比一格多几格、最深那台往南多伸几格。
pub(super) fn bulge(shapes: &[Vec<[i32; 3]>]) -> (i32, i32) {
    let extent = |axis: usize| {
        let one = shapes.iter().map(move |cells| {
            let at = cells.iter().map(|c| c[axis]);
            at.clone().max().unwrap_or(0) - at.min().unwrap_or(0)
        });
        one.max().unwrap_or(0)
    };
    (extent(0), extent(2))
}

/// 候选格 `p` 及其四向水平邻格都未占用己方方块时返回 `true`，避免新旧台位贴邻误接管道或传动。
pub(super) fn clear_of_mine(
    mine: &std::collections::BTreeSet<[mw_world::Coord; 3]>,
    p: mw_world::BlockPos,
) -> bool {
    const DIRS: [[i32; 3]; 5] = [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
    DIRS.into_iter().all(|d| {
        let q = p.offset(d);
        !mine.contains(&[q.x, q.y, q.z])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockPos;
    use std::collections::BTreeSet;

    #[test]
    fn clear_of_mine_keeps_one_block_horizontal_gap() {
        let mut mine = BTreeSet::new();
        mine.insert([10, 64, 20]);
        assert!(!clear_of_mine(&mine, BlockPos::new(10, 64, 20)));
        assert!(!clear_of_mine(&mine, BlockPos::new(11, 64, 20)));
        assert!(!clear_of_mine(&mine, BlockPos::new(9, 64, 20)));
        assert!(!clear_of_mine(&mine, BlockPos::new(10, 64, 21)));
        assert!(!clear_of_mine(&mine, BlockPos::new(10, 64, 19)));
        assert!(clear_of_mine(&mine, BlockPos::new(12, 64, 20)));
        assert!(clear_of_mine(&mine, BlockPos::new(11, 64, 21)));
    }
}
