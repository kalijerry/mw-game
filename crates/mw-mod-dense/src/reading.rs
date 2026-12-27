//! 两种设备给页面看的读数。

use crate::row::{PressSet, Wait, Work};
use crate::site::DenseSite;
use mw_endgame::dense_works::{Aim, Press, PressPlan, PressRig, Sinter, SinterRig};
use mw_world::BlockPos;

/// 压机的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressReading {
    /// 下一个坯怎么压。
    pub set: PressSet,
    /// 在压的坯。
    pub job: Option<Press>,
    /// 旁边的条件。
    pub rig: PressRig,
    /// 照眼下的条件，在压的（没有就是下一个）会怎样。
    pub plan: Option<PressPlan>,
    /// 手头有多少要用的粉。
    pub powder: u32,
    /// 手头几个粉套。
    pub sleeves: u32,
}

/// 烧结炉的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FurnaceReading {
    /// 下一颗往哪个取向烧。
    pub aim: Aim,
    /// 场眼下调在哪个取向；没烧过时没有。
    pub last: Option<Aim>,
    /// 在烧的坯。
    pub job: Option<Sinter>,
    /// 旁边的条件。
    pub rig: SinterRig,
}

/// 一台设备的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DenseReading {
    /// 分设备的部分。
    pub work: Result<PressReading, FurnaceReading>,
    /// 停着的原因。
    pub wait: Option<Wait>,
    /// 做成了几个。
    pub made: u64,
}

impl DenseSite {
    /// `pos` 处设备的读数。
    pub fn reading(&self, pos: BlockPos) -> Option<DenseReading> {
        let ids = self.ids?;
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let row = shared.rows.get(&pos)?;
        let work = match row.work {
            Work::Press { set, job } => {
                let rig = row.press_rig();
                let parts = ids.parts[usize::from(set.material)];
                Ok(PressReading {
                    set,
                    job,
                    rig,
                    plan: job.unwrap_or(set.start()).plan(&rig),
                    powder: row.stock([parts.clean, parts.ordinary][usize::from(set.ordinary)]),
                    sleeves: row.stock(ids.sleeve),
                })
            }
            Work::Furnace { aim, last, job } => Err(FurnaceReading {
                aim,
                last,
                job,
                rig: row.sinter_rig(),
            }),
        };
        Some(DenseReading {
            work,
            wait: row.wait(&ids),
            made: row.made,
        })
    }
}
