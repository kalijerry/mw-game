//! 各种后台任务的在途数量。结果每帧只收一次，新任务也每帧只派一次：在途太少，工作线程很快做完，
//! 剩下的时间都在等下一帧。所以按帧间隔和任务的平均耗时，派够大约一帧的活。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// 任务种类，次序与 `worker_ns` 相同。
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Generate,
    Light,
    Mesh,
}

/// 帧间隔按这个上限算。偶尔停顿很久之后，不必补派那么久的活。
const LONGEST_FRAME: Duration = Duration::from_millis(50);
/// 在途数量最多放大到基数的多少倍。
pub(super) const MOST: usize = 16;

/// 主线程每帧的工作量基数是按这么长的一帧定的，帧更长时按比例放宽。
const BASE_FRAME: Duration = Duration::from_millis(8);
/// 赶工时主线程每帧的工作量放大几倍。眼前一片空白时，宁可掉一点帧也要快点铺满。
const RUSH: u32 = 3;
/// 赶工最长持续多久。通常远没到就铺完了。
const RUSH_FOR: Duration = Duration::from_secs(4);

/// 后台有空时，一帧派发的任务最多放大到基数的几倍。再多的话，收结果和上传会把这一帧拖长。
const SPARE: usize = 3;
/// 每个工作线程一帧最多分到几个。线程少的机器多派也做不完，只会拖慢主线程，所以不放大。
const PER_WORKER: usize = 4;

/// 最近的帧间隔和各种任务的平均耗时。
#[derive(Default)]
pub(super) struct Depth {
    last: Option<Instant>,
    /// 平滑后的帧间隔。
    frame: Duration,
    /// 各种任务的平均耗时，还没做过时为零。
    job: [Duration; 3],
    /// 刚传送完的赶工期到什么时候，见 [`Depth::rush`]。
    rush_until: Option<Instant>,
}

impl Depth {
    /// 每次 `update` 开头调用一次。返回是否已有上一帧。
    pub(super) fn tick(&mut self, now: Instant, worker_ns: &[AtomicU64; 6]) -> bool {
        if self.rush_until.is_some_and(|until| now >= until) {
            self.rush_until = None;
        }
        let previous = self.last.replace(now);
        if let Some(last) = previous {
            let frame = now.duration_since(last).min(LONGEST_FRAME);
            self.frame = (self.frame * 3 + frame) / 4;
        }
        for (kind, job) in self.job.iter_mut().enumerate() {
            let [ns, jobs] = [kind, kind + 3].map(|i| worker_ns[i].load(Ordering::Relaxed));
            *job = Duration::from_nanos(ns.checked_div(jobs).unwrap_or(0));
        }
        previous.is_some()
    }

    /// 开始赶工：玩家跳到了一片没载入的地方。
    pub(super) fn rush(&mut self, now: Instant) {
        self.rush_until = Some(now + RUSH_FOR);
    }

    /// 赶工结束：活干完了。
    pub(super) fn calm(&mut self) {
        self.rush_until = None;
    }

    pub(super) fn rushing(&self) -> bool {
        self.rush_until.is_some()
    }

    fn haste(&self) -> u32 {
        if self.rushing() {
            RUSH
        } else {
            1
        }
    }

    /// 主线程一帧做多少件事：帧长不超过 [`BASE_FRAME`] 时是 `base`，更长时按比例增加。
    pub(super) fn per_frame(&self, base: usize) -> usize {
        let scaled = self.frame.as_nanos() * base as u128 / BASE_FRAME.as_nanos();
        usize::try_from(scaled).unwrap_or(base).max(base) * self.haste() as usize
    }

    /// 一帧派发多少个这种任务。平常是 [`Depth::per_frame`]；在途的不够工作线程做一帧时把缺口补上，
    /// 最多到基数的 [`SPARE`] 倍，不随帧长再放大。`limit` 是在途上限，`flying` 是还没收回的。
    pub(super) fn batch(&self, base: usize, threads: usize, limit: usize, flying: usize) -> usize {
        let usual = self.per_frame(base);
        let most = (base * SPARE).min(threads * PER_WORKER).max(usual);
        limit.saturating_sub(flying).clamp(usual, most)
    }

    /// 主线程一帧花多久：同样按帧长放宽，占一帧的比例不变。
    pub(super) fn time_per_frame(&self, base: Duration) -> Duration {
        base.max(base.mul_f64(self.frame.div_duration_f64(BASE_FRAME))) * self.haste()
    }

    /// `threads` 个线程、基数为 `base` 时，这种任务同时最多派多少个。不少于 `base`。
    pub(super) fn limit(&self, kind: Kind, threads: usize, base: usize) -> usize {
        let job = self.job[kind as usize].as_nanos();
        let per_frame = (self.frame.as_nanos() * threads as u128).checked_div(job);
        let wanted = usize::try_from(per_frame.unwrap_or(0)).unwrap_or(usize::MAX);
        wanted.clamp(base, base * MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 帧间隔稳定在 `frame_ms`、网格任务平均 `job_us` 时，4 线程基数 16 的在途上限。
    fn mesh_limit(frame_ms: u64, job_us: u64) -> usize {
        let ns: [AtomicU64; 6] = Default::default();
        ns[2].store(job_us * 1000 * 10, Ordering::Relaxed);
        ns[5].store(10, Ordering::Relaxed);
        let (mut depth, start) = (Depth::default(), Instant::now());
        for i in 0..60 {
            depth.tick(start + Duration::from_millis(frame_ms * i), &ns);
        }
        depth.limit(Kind::Mesh, 4, 16)
    }

    #[test]
    fn longer_frames_and_shorter_jobs_get_more_in_flight() {
        assert!((60..=64).contains(&mesh_limit(16, 1000)), "一帧能做 64 个");
        assert!((120..=128).contains(&mesh_limit(32, 1000)));
        assert_eq!(mesh_limit(1, 1000), 16, "帧很短时就是基数");
        assert_eq!(mesh_limit(16, 10), 256, "不超过上限");
        assert_eq!(mesh_limit(5000, 1000), mesh_limit(50, 1000), "停顿不算");
    }

    #[test]
    fn main_thread_work_grows_only_with_long_frames() {
        let work = |frame| {
            let depth = Depth {
                frame: Duration::from_millis(frame),
                ..Depth::default()
            };
            depth.per_frame(24)
        };
        assert_eq!([0, 4, 8, 16, 32].map(work), [24, 24, 24, 48, 96]);
    }

    #[test]
    fn a_rush_multiplies_main_thread_work_until_it_ends() {
        let (mut depth, start) = (Depth::default(), Instant::now());
        let ns: [AtomicU64; 6] = Default::default();
        depth.rush(start);
        assert_eq!(depth.per_frame(24), 24 * RUSH as usize);
        depth.tick(start + RUSH_FOR, &ns);
        assert_eq!(depth.per_frame(24), 24);
    }

    #[test]
    fn idle_workers_get_more_per_frame_but_not_without_bound() {
        let (mut depth, start) = (Depth::default(), Instant::now());
        assert_eq!(depth.batch(24, 23, 512, 0), 72, "全闲着");
        assert_eq!(depth.batch(24, 23, 512, 470), 42, "只补缺口");
        assert_eq!(depth.batch(24, 23, 512, 512), 24, "够做一帧时照旧");
        assert_eq!(depth.batch(24, 3, 512, 0), 24, "线程少时照旧");
        depth.frame = Duration::from_millis(32);
        assert_eq!(depth.batch(24, 23, 512, 0), 96, "帧已经长了就不再放大");
        depth.frame = Duration::ZERO;
        depth.rush(start);
        assert_eq!(
            depth.batch(24, 23, 512, 0),
            24 * RUSH as usize,
            "不和赶工叠加"
        );
    }

    #[test]
    fn nothing_measured_yet_means_the_base() {
        assert_eq!(Depth::default().limit(Kind::Generate, 4, 16), 16);
    }
}
