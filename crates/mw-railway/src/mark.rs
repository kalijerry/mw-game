//! 列车的画面数据：车头附近的一段线路、车头在上面的位置和车速。服务端算好发给客户端，
//! 客户端用 [`TrainMark::after`] 在两次更新之间接着走，不需要逐帧同步。

use crate::site::{within, Railway};
use crate::stock::{Loco, Wagon};
use crate::train::Train;
use crate::train::{Phase, UNIT};
use crate::Pos;

/// 车头前面带多长的线路，格。
const AHEAD: usize = 48;

/// 一列车。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrainMark {
    /// 机车。
    pub loco: Loco,
    /// 各节车和有没有装货，从车头往后。
    pub cars: Vec<(Wagon, bool)>,
    /// 从车尾到车头前方的轨格。
    pub trail: Vec<Pos>,
    /// 车头在 `trail` 上的位置，千分之一格。
    pub head: u64,
    /// 车头能走到的最远处，千分之一格。
    pub stop: u64,
    /// 车速，千分之一格每秒。
    pub speed: u64,
}

impl TrainMark {
    /// 又过了 `ms` 毫秒。
    pub fn after(mut self, ms: u64) -> Self {
        self.head = (self.head + self.speed * ms / 1000).min(self.stop);
        self
    }

    /// 第 `car` 节（0 是机车）中心的位置和行进方向（水平单位向量）。
    pub fn pose(&self, car: usize) -> ([f64; 3], [f64; 2]) {
        let back = car as u64 * UNIT;
        let s = self.head.saturating_sub(back);
        let last = self.trail.len() - 1;
        let i = ((s / UNIT) as usize).min(last.saturating_sub(1));
        let t = (s as f64 / UNIT as f64 - i as f64).clamp(0.0, 1.0);
        let (a, b) = (self.trail[i], self.trail[(i + 1).min(last)]);
        let at = [0, 1, 2].map(|k| a[k] as f64 + (b[k] - a[k]) as f64 * t);
        let way = [(b[0] - a[0]) as f64, (b[2] - a[2]) as f64];
        let way = if way == [0.0, 0.0] { [0.0, -1.0] } else { way };
        ([at[0] + 0.5, at[1], at[2] + 0.5], way)
    }
}

impl Railway {
    /// `center` 水平 `radius` 格以内的列车。
    pub fn marks(&self, center: Pos, radius: i32) -> Vec<TrainMark> {
        let near = self.trains.values().filter(|t| {
            let head = t.path[((t.head / UNIT) as usize).min(t.path.len() - 1)];
            within(head, center, radius)
        });
        near.map(|t| {
            if t.path.len() == 1 {
                return self.parked(t);
            }
            let tail = t.tail();
            let at = (t.head / UNIT) as usize;
            let end = (at + AHEAD).min(t.path.len() - 1);
            let trail = t.path[tail..=end].to_vec();
            let head = t.head - tail as u64 * UNIT;
            let moving = t.phase == Phase::Running && at < t.reserved;
            let bedded = self.track.get(t.path[at]).is_some_and(|r| r.bedded);
            let speed = if moving {
                t.pace(bedded, false) * 1000 / crate::TICK_MS
            } else {
                0
            };
            let stop =
                (t.reserved.saturating_sub(tail) as u64 * UNIT).min((end - tail) as u64 * UNIT);
            TrainMark {
                loco: t.loco,
                cars: t.cars.iter().map(|c| (c.wagon, c.loaded() > 0)).collect(),
                trail,
                head,
                stop: stop.max(head),
                speed,
            }
        })
        .collect()
    }

    /// 停站的列车没有走过的路可依：车厢顺着站台边的铁轨排开，只用来画，不占分区。
    fn parked(&self, t: &Train) -> TrainMark {
        let mut trail = vec![t.path[0]];
        let start = (0..4).find(|&d| self.track.next(t.path[0], d).is_some());
        let mut way = start.unwrap_or(0);
        while trail.len() <= t.cars.len() {
            let at = trail[trail.len() - 1];
            // 直、右、左：弯道上接着排，走到轨头为止。
            let step = [way, (way + 1) % 4, (way + 3) % 4]
                .into_iter()
                .find_map(|d| Some((d, self.track.next(at, d)?)));
            match step {
                Some((d, n)) if !trail.contains(&n) => {
                    (way, trail) = (d, [trail, vec![n]].concat())
                }
                _ => break,
            }
        }
        trail.reverse();
        let head = (trail.len() as u64 - 1) * UNIT;
        TrainMark {
            loco: t.loco,
            cars: t.cars.iter().map(|c| (c.wagon, c.loaded() > 0)).collect(),
            trail,
            head,
            stop: head,
            speed: 0,
        }
    }
}
