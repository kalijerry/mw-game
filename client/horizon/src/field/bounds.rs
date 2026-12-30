//! 构建每格高度上界及逐级取最大值的金字塔。

use super::{LEVELS, SIZE};

pub(super) fn pyramid(
    ground: &[[u16; 2]],
    trees: &[u32],
    expired: &impl Fn() -> bool,
) -> Option<Vec<Vec<u16>>> {
    let mut levels = Vec::with_capacity(LEVELS as usize);
    levels.push(tallest(ground, trees, expired)?);
    for level in 1..LEVELS {
        levels.push(halve(&levels[level as usize - 1], SIZE >> (level - 1)));
        if expired() {
            return None;
        }
    }
    Some(levels)
}

fn high_row(row: &[[u16; 2]]) -> [u16; SIZE] {
    // 坡上取整最多抬高半格。
    std::array::from_fn(|x| row[x][0].saturating_add(16).max(row[x][1]))
}

/// 每格里最高的东西：四角的地面和水面，再加上树。
fn tallest(ground: &[[u16; 2]], trees: &[u32], expired: &impl Fn() -> bool) -> Option<Vec<u16>> {
    let mut out = Vec::with_capacity(SIZE * SIZE);
    let mut north = high_row(&ground[..SIZE]);
    let mut vertical = [0; SIZE];
    for (z, trees) in trees.chunks_exact(SIZE).enumerate() {
        if z % 32 == 0 && expired() {
            return None;
        }
        let next = (z + 1) * SIZE;
        let south = ground
            .get(next..next + SIZE)
            .map_or_else(|| north, high_row);
        for ((slot, &a), &b) in vertical.iter_mut().zip(&north).zip(&south) {
            *slot = a.max(b);
        }
        let east = vertical[1..].iter().chain(&vertical[SIZE - 1..]);
        out.extend(
            vertical
                .iter()
                .zip(east)
                .zip(trees)
                .map(|((&west, &east), &tree)| {
                    let rise = ((tree >> 16) & 63) as u16;
                    west.max(east).saturating_add(rise * 32)
                }),
        );
        north = south;
    }
    Some(out)
}

/// 下一级：每 2×2 取最大值，保证上层不低于它盖住的任何一格。
fn halve(level: &[u16], side: usize) -> Vec<u16> {
    let mut out = Vec::with_capacity(level.len() / 4);
    for rows in level.chunks_exact(side * 2) {
        let (north, south) = rows.split_at(side);
        out.extend(
            north
                .chunks_exact(2)
                .zip(south.chunks_exact(2))
                .map(|(a, b)| a[0].max(a[1]).max(b[0]).max(b[1])),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarser_levels_never_hide_a_peak() {
        let level = [1, 2, 3, 9, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 7];
        let next = halve(&level, 4);
        assert_eq!(next, [2, 9, 5, 7]);
        assert_eq!(halve(&next, 2), [9]);
    }
}
