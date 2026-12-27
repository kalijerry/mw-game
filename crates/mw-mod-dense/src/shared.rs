//! 全部设备的运行态，按游戏整秒推进。

use crate::ids::DenseIds;
use crate::row::{Event, Row};
use mw_endgame::dense_works::{Pace, PressEvent, SinterEvent};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 还没被宿主取走的进展，报给任务书；不存档。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DenseDone {
    /// 压好几个坯，慢压和快压分开数。
    pub pressed: [u32; 2],
    /// 其中用普通粉压的。
    pub ordinary: u32,
    /// 不去应力压好的。
    pub unrelieved: u32,
    /// 裂了几个。
    pub cracked: u32,
    /// 各取向烧出几颗，与 `Aim::ALL` 同序。
    pub cores: [u32; 3],
    /// 没回压就合格的。
    pub clean: u32,
    /// 回压救回来的。
    pub repressed: u32,
    /// 散回粉的。
    pub scrapped: u32,
    /// 换过几次取向。
    pub realigned: u32,
}

impl DenseDone {
    fn count(&mut self, event: Event) {
        match event {
            Event::Press(job, PressEvent::Pressed) => {
                self.pressed[usize::from(job.pace == Pace::Fast)] += 1;
                self.ordinary += u32::from(!job.pure);
                self.unrelieved += u32::from(!job.relieve);
            }
            Event::Press(_, PressEvent::Cracked) => self.cracked += 1,
            Event::Sinter(aim, SinterEvent::Done { repressed }) => {
                self.cores[aim as usize] += 1;
                self.repressed += u32::from(repressed);
                self.clean += u32::from(!repressed);
            }
            Event::Sinter(_, SinterEvent::Scrapped) => self.scrapped += 1,
            Event::Sinter(_, SinterEvent::Realigned) => self.realigned += 1,
            Event::Sinter(_, SinterEvent::Repressing) => {}
        }
    }
}

#[derive(Default)]
pub(crate) struct Shared {
    pub rows: BTreeMap<BlockPos, Row>,
    pub last_s: u64,
    pub done: DenseDone,
}

impl Shared {
    /// 走到 `now_ms` 为止的每个整秒；供电是上一次求解记下的。
    pub fn elapse(&mut self, now_ms: u64, ids: &DenseIds) {
        let now_s = now_ms / 1_000;
        while self.last_s < now_s {
            if self.rows.values().all(|r| r.wait(ids).is_some()) {
                self.last_s = now_s;
                break;
            }
            self.last_s += 1;
            for row in self.rows.values_mut() {
                if let Some(event) = row.second(ids) {
                    self.done.count(event);
                }
            }
        }
    }
}
