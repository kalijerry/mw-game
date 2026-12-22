//! 水面有多像大海：浪有多大，水有多清。大海清，河湖浑。
//!
//! 不能只看眼前这几块：一低头头顶的水面就不在画面里了，视距调低时大海也只剩一小片。
//! 所以看它占已加载范围的几成，而且一个高度当过大海就一直是，直到换了地方重新加载。
use std::collections::{HashMap, HashSet};

/// 占到已加载范围的这么多开始像海，到后一个数完全是海。
const SHARE: [f32; 2] = [0.15, 0.4];
/// 加载的区块列少于这么多时看不出来。最低视距正好 25 列。
const ENOUGH: usize = 20;
/// 每秒向目标靠近的快慢。
const EASE: f32 = 0.7;
/// 最小的水塘波纹有多大，着色器里没列出高度的水也用它（`water_planar.wgsl` 里有同一个数）。
pub(super) const STILL: f32 = 0.3;

/// 总面积 `area` 格的水面，波纹是大海的几分之几：风吹过的水面越长，浪越大。
pub(super) fn liveliness(area: f32) -> f32 {
    let t = ((area.max(1.) / 1500.).log2() / (60000f32 / 1500.).log2()).clamp(0., 1.);
    STILL + (1. - STILL) * t * t * (3. - 2. * t)
}

/// 已加载的区块，按上下一整列计数。
#[derive(Default)]
pub(super) struct Loaded {
    keys: HashSet<[i32; 3]>,
    columns: HashMap<[i32; 2], u32>,
}

impl Loaded {
    pub fn add(&mut self, key: [i32; 3]) {
        if self.keys.insert(key) {
            *self.columns.entry([key[0], key[2]]).or_default() += 1;
        }
    }

    pub fn remove(&mut self, key: &[i32; 3]) {
        let column = [key[0], key[2]];
        if !self.keys.remove(key) {
            return;
        }
        if let Some(n) = self.columns.get_mut(&column) {
            *n -= 1;
            if *n == 0 {
                self.columns.remove(&column);
            }
        }
    }

    /// `area` 格的水有几成像海；加载得太少时说不准。
    pub fn seaward(&self, area: f32) -> Option<f32> {
        let columns = self.columns.len();
        let share = area / (columns as f32 * 256.);
        let t = ((share - SHARE[0]) / (SHARE[1] - SHARE[0])).clamp(0., 1.);
        (columns >= ENOUGH).then_some(t * t * (3. - 2. * t))
    }
}

/// 各高度的水有几成像海，记着见过的最大值，并慢慢变过去。
#[derive(Default)]
pub(super) struct Seas(HashMap<i32, [f32; 2]>);

impl Seas {
    /// 编号 `id` 的高度这一帧算几成。`now` 是 [`Loaded::seaward`]，`passed` 是离上一帧多少秒。
    pub fn settle(&mut self, id: i32, now: Option<f32>, passed: f32) -> f32 {
        let Some(now) = now else {
            // 刚进世界或刚换地方：先当成清水，旧的也不作数了。
            self.0.clear();
            return 1.;
        };
        let [most, shown] = self.0.entry(id).or_insert([now; 2]);
        *most = most.max(now);
        *shown += (*most - *shown) * (1. - (-passed.max(0.) * EASE).exp());
        *shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_agrees_on_the_smallest_ripples() {
        let source = include_str!("../shaders/top/water_planar.wgsl");
        assert!(source.contains(&format!("const STILL = {STILL};")));
    }

    /// 视距 `view` 时加载的范围。
    fn around(view: i32) -> Loaded {
        let mut loaded = Loaded::default();
        for x in -view..=view {
            for z in -view..=view {
                loaded.add([x, 3, z]);
                loaded.add([x, 4, z]);
            }
        }
        loaded
    }

    #[test]
    fn a_sea_stays_a_sea_at_every_view_distance() {
        for view in [2, 4, 8, 12] {
            let wide = (view * 2 + 1) as f32 * 16.;
            let loaded = around(view);
            assert_eq!(loaded.seaward(wide * wide), Some(1.), "视距 {view} 的大海");
            assert_eq!(loaded.seaward(wide * wide * 0.1), Some(0.), "河");
        }
    }

    #[test]
    fn loading_and_unloading_keep_count_of_columns() {
        let mut loaded = around(2);
        loaded.add([0, 3, 0]);
        assert!(loaded.seaward(1.).is_some());
        for x in -2..=2 {
            loaded.remove(&[x, 3, 0]);
            loaded.remove(&[x, 3, 0]);
        }
        assert_eq!(loaded.columns.len(), 25, "上面还有一层");
        for x in -2..=2 {
            loaded.remove(&[x, 4, 0]);
            loaded.remove(&[x, 4, 1]);
            loaded.remove(&[x, 3, 1]);
        }
        assert_eq!(loaded.seaward(1.), None, "剩下的太少");
    }

    #[test]
    fn walking_inland_does_not_muddy_the_sea() {
        let mut seas = Seas::default();
        assert_eq!(seas.settle(7, None, 0.), 1., "还没加载好先当清水");
        assert_eq!(seas.settle(7, Some(1.), 0.), 1.);
        assert_eq!(seas.settle(7, Some(0.), 9.), 1., "走远了还是海");
        assert_eq!(seas.settle(8, Some(0.), 9.), 0., "别的高度是河");
        let grown = seas.settle(8, Some(1.), 0.5);
        assert!(grown > 0.1 && grown < 0.9, "慢慢变清：{grown}");
        seas.settle(7, None, 0.);
        assert_eq!(seas.settle(7, Some(0.), 0.), 0., "换了地方重新认");
    }
}
