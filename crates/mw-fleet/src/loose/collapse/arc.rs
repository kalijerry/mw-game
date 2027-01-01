//! 单轴旋转的连续碰撞。静止格和转动格在转轴方向完全对齐，仅需检查平面内四条分离轴。
use super::{CollapseBody, Contacts, Hinge, Stop, Turn};
use crate::Catalog;
use mw_world::{BlockAccess, Coord};

const EPS: f64 = 1e-10;

impl CollapseBody {
    pub(super) fn sweep_arc<W: BlockAccess + ?Sized>(
        &self,
        h: &Hinge,
        world: &W,
        catalog: &Catalog,
        end: f64,
    ) -> Result<Option<Contacts>, Stop> {
        let begin = self.motion.tilt;
        let (a, b) = (Turn::at(begin), Turn::at(end));
        // 每个角点到弦的最大距离 ≤ R Δθ²/8，半角正切的增量 ≥ Δθ/2。
        let pad = 0.5 * h.radius * (end - begin).powi(2) + EPS;
        let mut block_at = super::probe(world);
        let mut hit = None;
        let mut unloaded = None;
        for &i in &h.shell {
            let p = self.cells[i].0;
            let center = h.center(p);
            let from = a.rotate(center);
            let to = b.rotate(center);
            let range = |k: usize| {
                let low = (from[k] - a.extent()).min(to[k] - b.extent()) - pad;
                let high = (from[k] + a.extent()).max(to[k] + b.extent()) + pad;
                low.floor() as Coord..high.ceil() as Coord
            };
            // 同一角点可能恰好落在两块地形的接缝上，每个源格只结算一次。
            let mut witness = None;
            for u in range(0) {
                for v in range(1) {
                    let at = h.world(p, u, v)?;
                    let block = block_at(at);
                    if block.is_some_and(|id| !catalog.solid(id)) {
                        continue;
                    }
                    let fixed = [u as f64 + 0.5, v as f64 + 0.5];
                    // 上一步后地形被卸载或宿主未成功移除原格，不能继续穿过。
                    if a.overlaps(from, fixed) {
                        return Err(if block.is_none() {
                            Stop::Unloaded(at)
                        } else {
                            Stop::Crowded
                        });
                    }
                    let Some((t, arm)) = first_contact(center, fixed, begin, end) else {
                        continue;
                    };
                    if block.is_none() {
                        if unloaded.is_none_or(|(first, _)| t < first) {
                            unloaded = Some((t, at));
                        }
                    } else if witness
                        .is_none_or(|(first, r, _)| t < first || (t == first && arm > r))
                    {
                        witness = Some((t, arm, at));
                    }
                }
            }
            if let Some((t, arm, at)) = witness {
                self.contact(&mut hit, catalog, at, i, (t, arm));
            }
        }
        if let Some((t, at)) = unloaded {
            if hit.as_ref().is_none_or(|c| t <= c.progress + EPS) {
                return Err(Stop::Unloaded(at));
            }
        }
        Ok(hit)
    }
}

// 两个单位方格在每条轴上的投影半径之和是 (1 + cos θ + sin θ)/2。
// 令 t = tan(θ/2)，投影区间相交等价于 |a t² + b t + c| ≤ 1 + t。
// 四条轴各有两个有向分离条件，逐个求首次从外进入的根，避免高速长柱穿过薄墙。
fn first_contact([x, y]: [f64; 2], [u, v]: [f64; 2], begin: f64, end: f64) -> Option<(f64, f64)> {
    let axes = [
        [-x - u, 2.0 * y, x - u],
        [-y - v, -2.0 * x, y - v],
        [-u - x, -2.0 * v, u - x],
        [-v - y, 2.0 * u, v - y],
    ];
    let mut best = None;
    for [a, b, c] in axes {
        for side in [-1.0, 1.0] {
            let (a, b, c) = (side * a, side * b - 1.0, side * c - 1.0);
            let disc = b * b - 4.0 * a * c;
            if disc <= 0.0 {
                continue;
            }
            // 只取导数为负的根，避免把正在离开的面当成碰撞。
            let slope = disc.sqrt();
            let t = if a == 0.0 {
                if b >= 0.0 {
                    continue;
                }
                -c / b
            } else if b < 0.0 {
                2.0 * c / (slope - b)
            } else {
                (-b - slope) / (2.0 * a)
            };
            if t < begin - EPS || t > end + EPS {
                continue;
            }
            let enters = axes.iter().all(|&[a, b, c]| {
                let d = (a * t + b) * t + c;
                let gap = d.abs() - (1.0 + t);
                let side = d.signum();
                let rate = side * (2.0 * a * t + b) - 1.0;
                gap < -EPS || (gap <= EPS && (rate < -EPS || (rate.abs() <= EPS && side * a < 0.0)))
            });
            if enters {
                // 有向间距对角度求导即为法向力臂，在根处恰为多项式导数的一半。
                let t = t.clamp(begin, end);
                let arm = slope * 0.5;
                if best.is_none_or(|(old, r)| t < old || (t == old && arm > r)) {
                    best = Some((t, arm));
                }
            }
        }
    }
    best
}
