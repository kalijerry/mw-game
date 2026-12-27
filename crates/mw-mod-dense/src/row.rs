//! 一台设备：设置、在做的坯、欠着没放下的东西，和它一秒怎么走。

use crate::ids::DenseIds;
use mw_endgame::dense_works::{
    Aim, Pace, Press, PressEvent, PressRig, Sinter, SinterEvent, SinterRig, MATERIALS,
};
use mw_machine::Machine as Tray;
use mw_power::Port;
use std::sync::{RwLock, Weak};

/// 停着的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// 出料口放不下，先搬走。
    Full,
    /// 粉不够一个坯。
    Powder,
    /// 没有粉套。
    Sleeve,
    /// 设了去应力，旁边却没有去应力炉。
    Oven,
    /// 没有待烧的坯。
    Blank,
    /// 手头的坯没有设备认这个取向。
    Unsuited,
    /// 冷却水不够。
    Cooling,
    /// 电不够。
    Power,
}

/// 压机下一个坯怎么压。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PressSet {
    /// 压哪种料，[`MATERIALS`] 里的序号。
    pub material: u8,
    /// 改用普通粉；默认用净粉。
    pub ordinary: bool,
    /// 快压还是慢压。
    pub pace: Pace,
    /// 级间不去应力；默认去。
    pub skip_relief: bool,
}

impl PressSet {
    /// 照这个设置开一个坯。
    pub const fn start(&self) -> Press {
        Press::new(self.material, !self.ordinary, self.pace, !self.skip_relief)
    }

    /// 要多少粉。
    pub fn powder(&self) -> u32 {
        MATERIALS[usize::from(self.material)].powder(!self.ordinary)
    }
}

/// 两种设备各自的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    Press {
        set: PressSet,
        job: Option<Press>,
    },
    Furnace {
        aim: Aim,
        last: Option<Aim>,
        job: Option<Sinter>,
    },
}

impl Work {
    pub fn new(press: bool) -> Self {
        match press {
            true => Self::Press {
                set: PressSet::default(),
                job: None,
            },
            false => Self::Furnace {
                aim: Aim::default(),
                last: None,
                job: None,
            },
        }
    }

    pub const fn is_press(&self) -> bool {
        matches!(self, Self::Press { .. })
    }
}

/// 一台做完一件事，报给上层累计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Press(Press, PressEvent),
    Sinter(Aim, SinterEvent),
}

pub(crate) struct Row {
    pub work: Work,
    /// 出料口放不下的东西：物品和件数。
    pub owed: Vec<(u32, u32)>,
    /// 做成了几个。
    pub made: u64,
    pub ovens: u32,
    pub sensitive: u32,
    pub shields: u32,
    /// 冷却水分到的千分比。
    pub cold: u64,
    /// 贴着够冷的超导磁体。
    pub field: bool,
    pub tray: Option<Weak<RwLock<Tray>>>,
    pub index: Option<usize>,
    pub port: Option<Port>,
    pub grid_tier: u8,
    pub powered: bool,
}

impl Row {
    pub fn new(press: bool) -> Self {
        Self {
            work: Work::new(press),
            owed: Vec::new(),
            made: 0,
            ovens: 0,
            sensitive: 0,
            shields: 0,
            cold: 0,
            field: false,
            tray: None,
            index: None,
            port: None,
            grid_tier: 0,
            powered: false,
        }
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Tray) -> R) -> Option<R> {
        let m = self.tray.as_ref().and_then(Weak::upgrade)?;
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut m))
    }

    pub fn stock(&self, item: u32) -> u32 {
        self.with(|m| m.input.count(item)).unwrap_or(0)
    }

    pub fn press_rig(&self) -> PressRig {
        PressRig {
            ovens: self.ovens,
            field: self.field,
            powered: self.powered,
        }
    }

    pub fn sinter_rig(&self) -> SinterRig {
        SinterRig {
            cold: self.cold,
            field: self.field,
            sensitive: self.sensitive,
            shields: self.shields,
            powered: self.powered,
        }
    }

    /// 手头第一种能按 `aim` 烧的坯；全都不合适时是错误里的原因。
    pub fn next_blank(&self, ids: &DenseIds, aim: Aim) -> Result<u8, Wait> {
        let mut found = Wait::Blank;
        for (i, parts) in ids.parts.iter().enumerate() {
            if self.stock(parts.blank) > 0 {
                if parts.cores[aim as usize].is_some() {
                    return Ok(i as u8);
                }
                found = Wait::Unsuited;
            }
        }
        Err(found)
    }

    /// 除了电以外还缺什么。
    fn lacks(&self, ids: &DenseIds) -> Option<Wait> {
        match &self.work {
            Work::Press { set, job } => {
                let relieve = job.map_or(!set.skip_relief, |j| j.relieving());
                if relieve && self.ovens == 0 {
                    return Some(Wait::Oven);
                }
                if job.is_some() {
                    return None;
                }
                let parts = &ids.parts[usize::from(set.material)];
                let powder = [parts.clean, parts.ordinary][usize::from(set.ordinary)];
                if !self.owed.is_empty() {
                    Some(Wait::Full)
                } else if self.stock(powder) < set.powder() {
                    Some(Wait::Powder)
                } else {
                    (self.stock(ids.sleeve) == 0).then_some(Wait::Sleeve)
                }
            }
            Work::Furnace { aim, job, .. } => {
                if job.is_none() {
                    if !self.owed.is_empty() {
                        return Some(Wait::Full);
                    }
                    if let Err(wait) = self.next_blank(ids, *aim) {
                        return Some(wait);
                    }
                }
                (!self.sinter_rig().cooled()).then_some(Wait::Cooling)
            }
        }
    }

    pub fn wait(&self, ids: &DenseIds) -> Option<Wait> {
        let lacks = self.lacks(ids);
        lacks.or_else(|| (!self.powered).then_some(Wait::Power))
    }

    pub fn wants_power(&self, ids: &DenseIds) -> bool {
        self.lacks(ids).is_none()
    }
}
