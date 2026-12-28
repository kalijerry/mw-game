//! 大船受力按块汇总的公共部分：把点按 8 格立方块、块内按 1 格高的层分组，再判断整组在水上还是水下。
//!
//! 只在元素多于 [`BULK_OVER`] 时启用，小载具仍走逐格逐面的原路径。
//! 块内水面一致与否靠八个角和中心取样判断，比取样间距小、又正好落在中间的水面起伏会被忽略。
use crate::body::Frame;
use rapier3d::prelude::Vector;
use std::ops::Range;

/// 元素数超过这个值才按块汇总。
pub(crate) const BULK_OVER: usize = 4096;
/// 块边长（格）。
const BLOCK: f32 = 8.0;

/// 一组点的汇总量。
pub(crate) trait Sum<T>: Default {
    /// 计入一个点。
    fn add(&mut self, item: &T);
}

/// 一组点：中心点的包围盒、在 [`Tree::items`] 里的范围和汇总量。
pub(crate) struct Node<A> {
    lo: Vector,
    hi: Vector,
    pub items: Range<usize>,
    pub sum: A,
}

/// 按位置分好组的点。
pub(crate) struct Tree<T, A> {
    pub items: Vec<T>,
    /// 每块：整块的节点和它的各层。
    blocks: Vec<(Node<A>, Vec<Node<A>>)>,
}

/// 一组点相对局地水面的位置。深度为正是水下。
#[derive(Clone, Copy)]
pub(crate) enum Level {
    /// 水面高度不一致，要逐个查。
    Mixed,
    /// 整组所在的列都没有水。
    Dry,
    /// 水面高度一致。
    At(f32),
}

fn node<T, A: Sum<T>>(all: &[T], range: Range<usize>, at: impl Fn(&T) -> Vector) -> Node<A> {
    let (mut lo, mut hi) = (Vector::splat(f32::MAX), Vector::splat(f32::MIN));
    let mut sum = A::default();
    for item in &all[range.clone()] {
        let p = at(item);
        lo = lo.min(p);
        hi = hi.max(p);
        sum.add(item);
    }
    Node {
        lo,
        hi,
        items: range,
        sum,
    }
}

/// 相同键的连续段。
fn runs<T>(all: &[T], range: Range<usize>, key: impl Fn(&T) -> [i32; 3]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for i in range {
        match out.last_mut() {
            Some(r) if key(&all[r.start]) == key(&all[i]) => r.end = i + 1,
            _ => out.push(i..i + 1),
        }
    }
    out
}

impl<T, A: Sum<T>> Tree<T, A> {
    /// 分组。同一组里保持原来的先后次序。
    pub fn new(mut items: Vec<T>, at: impl Fn(&T) -> Vector + Copy) -> Self {
        let block = |t: &T| {
            let p = at(t);
            [p.x, p.y, p.z].map(|v| (v / BLOCK).floor() as i32)
        };
        let layer = |t: &T| [at(t).y.floor() as i32, 0, 0];
        items.sort_by_cached_key(|t| (block(t), layer(t)));
        let blocks = runs(&items, 0..items.len(), block)
            .into_iter()
            .map(|r| {
                let layers = runs(&items, r.clone(), layer)
                    .into_iter()
                    .map(|l| node(&items, l, at))
                    .collect();
                (node(&items, r, at), layers)
            })
            .collect();
        Self { items, blocks }
    }

    /// 从整块往下看：`take` 返回 `true` 表示这一组已经整组算完，否则继续拆到层；
    /// 层也没算完时交给 `each` 逐个算。
    pub fn walk(
        &self,
        f: &Frame,
        mut take: impl FnMut(&Node<A>, Level) -> bool,
        mut each: impl FnMut(&T, Level),
    ) {
        for (block, layers) in &self.blocks {
            let level = level_of(f, block.lo, block.hi);
            if !matches!(level, Level::Mixed) && take(block, level) {
                continue;
            }
            for layer in layers {
                if !matches!(level, Level::Mixed) && take(layer, level) {
                    continue;
                }
                for item in &self.items[layer.items.clone()] {
                    each(item, level);
                }
            }
        }
    }
}

/// 在包围盒八角和中心取水面高度。
fn level_of(f: &Frame, lo: Vector, hi: Vector) -> Level {
    if !f.near_water() {
        return Level::Dry;
    }
    let at = |i: usize| {
        let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
        Vector::new(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        )
    };
    let first = f.water().level_at(f.out((lo + hi) * 0.5));
    for i in 0..8 {
        if f.water().level_at(f.out(at(i))) != first {
            return Level::Mixed;
        }
    }
    first.map_or(Level::Dry, Level::At)
}

impl Level {
    /// 外面坐标 `p` 处的有符号水深。
    pub fn depth(self, f: &Frame, p: Vector) -> f32 {
        match self {
            Self::Mixed => f.water().depth(p),
            Self::Dry => f32::NEG_INFINITY,
            Self::At(level) => (level - p.y) * f.water().normal.y,
        }
    }

    /// 局部包围盒里各点水深的最小值和最大值。
    pub fn range(self, f: &Frame, lo: Vector, hi: Vector) -> (f32, f32) {
        let mid = self.depth(f, f.out((lo + hi) * 0.5));
        if !mid.is_finite() {
            return (mid, mid);
        }
        let grow = f.un_turn(Vector::Y * f.water().normal.y).abs();
        let span = grow.dot((hi - lo) * 0.5);
        (mid - span, mid + span)
    }
}

impl<A> Node<A> {
    /// 这一组中心点的水深范围。
    pub fn depths(&self, f: &Frame, level: Level) -> (f32, f32) {
        level.range(f, self.lo, self.hi)
    }
}
