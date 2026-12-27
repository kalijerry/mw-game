//! 爬升器和一趟行程。位置和时刻用整数算，不积累误差。

/// 爬升器型号。快车少载，慢车多载。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Climber {
    /// 快车：急件。
    Fast,
    /// 慢车：大宗。
    Freight,
}

impl Climber {
    /// 自重，公斤。
    pub fn tare_kg(self) -> u32 {
        match self {
            Climber::Fast => 4_000,
            Climber::Freight => 8_000,
        }
    }

    /// 最多载货，公斤。
    pub fn cargo_kg(self) -> u32 {
        match self {
            Climber::Fast => 3_000,
            Climber::Freight => 20_000,
        }
    }

    /// 走一段缆要多少游戏毫秒。
    pub fn segment_ms(self) -> u64 {
        match self {
            Climber::Fast => 20_000,
            Climber::Freight => 60_000,
        }
    }
}

/// 行驶方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// 上行。
    Up,
    /// 下行。
    Down,
}

/// 一趟行程：发车时就定下了全部时刻。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trip {
    /// 型号。
    pub climber: Climber,
    /// 方向。
    pub direction: Direction,
    /// 载货公斤。
    pub cargo_kg: u32,
    /// 发车时刻。
    pub departed_ms: u64,
}

impl Trip {
    /// 到达时刻。
    pub fn arrives_ms(&self, segments: u32) -> u64 {
        self.departed_ms + u64::from(segments) * self.climber.segment_ms()
    }

    /// 某时刻离地面的高度，单位千分之一段；不在途中返回 `None`。
    pub fn height_at(&self, now_ms: u64, segments: u32) -> Option<u64> {
        if now_ms < self.departed_ms || now_ms > self.arrives_ms(segments) {
            return None;
        }
        let run = (now_ms - self.departed_ms) * 1_000 / self.climber.segment_ms();
        Some(match self.direction {
            Direction::Up => run,
            Direction::Down => u64::from(segments) * 1_000 - run,
        })
    }

    /// 和另一趟在途中交错时的高度（千分之一段）。两车从不重合返回 `None`。
    pub(crate) fn crossing(&self, other: &Trip, segments: u32) -> Option<u64> {
        let from = self.departed_ms.max(other.departed_ms);
        let to = self.arrives_ms(segments).min(other.arrives_ms(segments));
        if from > to {
            return None;
        }
        let gap = |t: u64| {
            let a = self.height_at(t, segments).unwrap_or(0) as i64;
            a - other.height_at(t, segments).unwrap_or(0) as i64
        };
        let (start, end) = (gap(from), gap(to));
        if start != 0 && end != 0 && (start > 0) == (end > 0) {
            return None;
        }
        // 高度差随时间单调，二分找到第一次相遇。
        let (mut lo, mut hi) = (from, to);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let g = gap(mid);
            if g == 0 || (g > 0) != (start > 0) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        self.height_at(lo, segments)
    }
}
