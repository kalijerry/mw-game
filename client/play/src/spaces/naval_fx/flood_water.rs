//! 进水水面该铺在哪：只铺在船壳围住的格子里，按进水比例从舱底往上灌。

use std::collections::BTreeMap;

/// 水面上的一格。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WaterTile {
    /// 载具自己的格子坐标。
    pub(super) cell: [i32; 3],
    /// 水面在这一格里的高度，0 到 1。
    pub(super) height: f32,
    /// 是否贴着船壳，白沫只出现在这些格子上。
    pub(super) wall: bool,
}

/// 一排格子里最靠两头的方块。
fn widen(ends: &mut BTreeMap<[i32; 2], (i32, i32)>, row: [i32; 2], at: i32) {
    let e = ends.entry(row).or_insert((at, at));
    *e = (e.0.min(at), e.1.max(at));
}

/// 船壳围住的空格：下面有方块托着，前后左右至少三面有舱壁（容许破了一面）。
/// 按高度从低到高排。甲板外、船舷外和没有舱的船板一格都不算。
pub(super) fn interior(solid: &[[i32; 3]]) -> Vec<([i32; 3], bool)> {
    let set: std::collections::BTreeSet<[i32; 3]> = solid.iter().copied().collect();
    // 各方向上每一排的两端，键是另外两个坐标。
    let (mut xs, mut zs, mut ys) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for &[x, y, z] in &set {
        widen(&mut xs, [y, z], x);
        widen(&mut zs, [x, y], z);
        widen(&mut ys, [x, z], y);
    }
    let mut out = Vec::new();
    for (&[y, z], &(from, to)) in &xs {
        for x in from..=to {
            // 横向两端之外一定缺一面；另外三面齐了的破口格由相邻排覆盖不到，少画无妨。
            if set.contains(&[x, y, z]) || !ys.get(&[x, z]).is_some_and(|e| e.0 < y) {
                continue;
            }
            let along_z = zs.get(&[x, y]);
            let walls = u8::from(from < x)
                + u8::from(to > x)
                + u8::from(along_z.is_some_and(|e| e.0 < z))
                + u8::from(along_z.is_some_and(|e| e.1 > z));
            if walls >= 3 {
                let beside = [[-1, 0], [1, 0], [0, -1], [0, 1]]
                    .iter()
                    .any(|[dx, dz]| set.contains(&[x + dx, y, z + dz]));
                out.push(([x, y, z], beside));
            }
        }
    }
    out.sort_by_key(|(c, _)| (c[1], c[2], c[0]));
    out
}

/// 灌了 `pct`（0 到 1）的舱水面所在那一层的格子。`cells` 须是 [`interior`] 的结果。
pub(super) fn surface(cells: &[([i32; 3], bool)], pct: f32) -> Vec<WaterTile> {
    let want = cells.len() as f32 * pct.clamp(0.0, 1.0);
    if want <= 0.0 {
        return Vec::new();
    }
    let mut below = 0;
    for layer in cells.chunk_by(|a, b| a.0[1] == b.0[1]) {
        if (below + layer.len()) as f32 >= want || below + layer.len() == cells.len() {
            // 太薄会和舱底抢画面，太满会和甲板抢画面。
            let height = ((want - below as f32) / layer.len() as f32).clamp(0.12, 0.92);
            let tile = |&(cell, wall)| WaterTile { cell, height, wall };
            return layer.iter().map(tile).collect();
        }
        below += layer.len();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 宽 5、长 7、舷高 2 的敞口船壳。
    fn open_hull() -> Vec<[i32; 3]> {
        let mut out = Vec::new();
        for x in -2i32..=2 {
            for z in -3i32..=3 {
                out.push([x, 0, z]);
                if x.abs() == 2 || z.abs() == 3 {
                    out.extend([[x, 1, z], [x, 2, z]]);
                }
            }
        }
        out
    }

    #[test]
    fn water_stays_inside_the_hull_and_rises_with_the_flood() {
        let inside = interior(&open_hull());
        assert_eq!(inside.len(), 3 * 5 * 2, "只有舱里的两层");
        for (pct, layer, height) in [(0.25, 1, 0.5), (0.9, 2, 0.8)] {
            let water = surface(&inside, pct);
            assert_eq!(water.len(), 15);
            for t in water {
                let [x, y, z] = t.cell;
                assert!(x.abs() <= 1 && z.abs() <= 2 && y == layer, "{t:?}");
                assert!((t.height - height).abs() < 1e-5, "{t:?}");
            }
        }
    }

    #[test]
    fn a_flat_deck_or_loose_wreck_holds_no_water() {
        let raft: Vec<[i32; 3]> = (0..6)
            .flat_map(|x| (0..9).map(move |z| [x, 0, z]))
            .collect();
        assert!(interior(&raft).is_empty());
        let scattered = [[0, 0, 0], [6, 1, 2], [-4, 0, 9]];
        assert!(interior(&scattered).is_empty());
        assert!(surface(&[], 1.0).is_empty());
    }
}
