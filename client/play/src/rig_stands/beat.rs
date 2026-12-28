//! 动作跟着手上那批走：一批是整数轮动作，进度到哪，部件就摆到哪。
//!
//! 进度相同、周期相同，姿态就相同。缺电走得慢，动作跟着慢。只用于画面。

use mw_factory_host::Beat;

/// 短于这么久的批，两次询问之间可能已经换批，按时长自己循环。
const SHORT: f32 = 2.;
/// 动作最快一批这么多秒，再短也不让部件抽搐。
const FASTEST: f32 = 0.5;

/// 没有在做的批为 `None`，否则是做完的份额和这批的秒数。
pub(super) fn exact(beat: Beat) -> Option<(f32, f32)> {
    (beat.tenths > 0).then(|| {
        let done = f32::from(beat.done) / f32::from(u16::MAX);
        (done, f32::from(beat.tenths) / 10.)
    })
}

/// 联机时两次回答之间怎么往前推。
#[derive(Clone, Copy, Debug)]
pub(super) struct Pace {
    done: f32,
    seconds: f32,
    /// 实际进度是名义速度的几倍；缺电时小于 1。
    rate: f32,
}

impl Pace {
    /// 听到一次回答。`before` 是上一份和它到现在的秒数。
    pub fn heard(before: Option<(Pace, f32)>, beat: Beat) -> Option<Self> {
        let (done, seconds) = exact(beat)?;
        let same = before.filter(|(p, _)| p.seconds == seconds);
        let rate = match same {
            Some((p, since)) if done >= p.done && since > 0. => {
                ((done - p.done) * seconds / since).clamp(0., 1.)
            }
            // 换了下一批，速度照旧。
            Some((p, _)) => p.rate,
            None => 1.,
        };
        Some(Self {
            done,
            seconds,
            rate,
        })
    }

    /// 回答过去 `elapsed` 秒后估计的进度和这批的秒数。
    pub fn now(&self, elapsed: f32) -> (f32, f32) {
        let done = if self.seconds < SHORT {
            (self.done + elapsed / self.seconds).fract()
        } else {
            (self.done + elapsed * self.rate / self.seconds).min(1.)
        };
        (done, self.seconds)
    }
}

/// 动作时间该走到哪（毫秒）。`ran_ms` 是现在走到的地方：就近跳到和进度对得上的时刻，
/// 这样换批时接得上，不倒转。
pub(super) fn follow(ran_ms: u64, done: f32, seconds: f32, cycle: f32) -> u64 {
    let rounds = (seconds.max(FASTEST) / cycle).round().max(1.);
    let span = ((rounds * cycle * 1000.) as i64).max(1);
    let want = (f64::from(done) * span as f64) as i64;
    let now = ran_ms as i64;
    let mut ahead = (want - now).rem_euclid(span);
    if ahead > span / 2 && now + ahead >= span {
        ahead -= span;
    }
    (now + ahead) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beat(done: f32, seconds: f32) -> Beat {
        Beat::of((done * seconds * 1000.) as u64, (seconds * 1000.) as u64)
    }

    #[test]
    fn the_same_progress_gives_the_same_pose() {
        // 六秒一批、两秒一轮：一批三轮。
        for ran in [0, 6_000, 12_000, 60_000] {
            let at = follow(ran, 0.5, 6., 2.);
            assert_eq!(at % 6_000, 3_000, "{ran}");
        }
        assert_eq!(follow(5_900, 0., 6., 2.), 6_000, "换批接着往前走");
        assert_eq!(follow(3_100, 0.5, 6., 2.), 3_000, "估快了就退一点");
    }

    #[test]
    fn half_power_moves_half_as_fast() {
        let start = Pace::heard(None, beat(0.1, 10.));
        let full = Pace::heard(start.map(|p| (p, 1.)), beat(0.2, 10.)).unwrap();
        let half = Pace::heard(start.map(|p| (p, 1.)), beat(0.15, 10.)).unwrap();
        let moved = |p: Pace| p.now(1.).0 - p.now(0.).0;
        assert!((moved(full) - 0.1).abs() < 0.002, "{}", moved(full));
        assert!((moved(half) - 0.05).abs() < 0.002, "{}", moved(half));
    }

    #[test]
    fn no_batch_means_no_pace_and_long_ones_stop_at_the_end() {
        assert!(Pace::heard(None, Beat::default()).is_none());
        let pace = Pace::heard(None, beat(0.9, 10.)).unwrap();
        assert_eq!(pace.now(30.).0, 1.);
        let quick = Pace::heard(None, beat(0.5, 1.)).unwrap();
        assert!((quick.now(0.75).0 - 0.25).abs() < 0.01);
    }
}
