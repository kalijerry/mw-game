//! 一个世界里登记的发运场、就位座、胎架和吊机，以及在途的件。

use std::collections::BTreeMap;

use crate::grid::Grid;
use crate::job::{CRADLE, JOBS};
use crate::{Blocked, LiftRefusal, Pos};

/// 为什么发不出去。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 缺这一样料。
    Material(&'static str),
    NoCarrier,
    /// 支座吊具不够。
    NoCradle(u32),
    /// 找不到通到就位座的路。
    NoRoute,
    /// 路过不去：卡在哪一项，以及哪一格。
    Blocked(Blocked, Option<Pos>),
    Lift(LiftRefusal),
    /// 预拼胎架不够：要几个、有几个。
    NoJig(u32, u32),
    PadBusy,
    /// 件到了，就位座出货格满着。
    OutputFull,
}

/// 在途的一批。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub pad: Pos,
    pub job: u8,
    pub parts: u32,
    pub elapsed: u64,
    pub total: u64,
    pub water: bool,
    pub tandem: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Yard {
    pub(crate) job: u8,
    pub(crate) parts: u8,
    pub(crate) run: Option<Run>,
    pub(crate) stall: Option<Stall>,
}

/// 一次交货，记任务用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub job: u8,
    pub split: bool,
    pub water: bool,
    pub tandem: bool,
}

/// 发运场页面要的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YardView {
    pub job: u8,
    pub parts: u8,
    pub run: Option<Run>,
    pub stall: Option<Stall>,
}

/// 一个世界里的大件运输。
#[derive(Clone, Debug, Default)]
pub struct Depot {
    pub(crate) grid: Grid,
    pub(crate) yards: BTreeMap<Pos, Yard>,
    pub(crate) pads: std::collections::BTreeSet<Pos>,
    pub(crate) jigs: std::collections::BTreeSet<Pos>,
    pub(crate) cranes: BTreeMap<Pos, u8>,
    pub(crate) rest: u64,
    pub(crate) done: Vec<Delivery>,
}

impl Depot {
    pub fn grid_mut(&mut self) -> &mut Grid {
        &mut self.grid
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn add_yard(&mut self, at: Pos) {
        self.yards.entry(at).or_insert(Yard {
            parts: 1,
            ..Yard::default()
        });
    }

    pub fn add_pad(&mut self, at: Pos) {
        self.pads.insert(at);
    }

    pub fn add_jig(&mut self, at: Pos) {
        self.jigs.insert(at);
    }

    /// `kind` 是 [`CRANES`] 的下标。
    pub fn add_crane(&mut self, at: Pos, kind: u8) {
        self.cranes.insert(at, kind.min(1));
    }

    /// 拆掉 `at` 处的场、座、胎架或吊机。拆发运场返回在途那批要退的料。
    pub fn remove(&mut self, at: Pos) -> Vec<(&'static str, u32)> {
        self.pads.remove(&at);
        self.jigs.remove(&at);
        self.cranes.remove(&at);
        let run = self.yards.remove(&at).and_then(|y| y.run);
        run.map_or_else(Vec::new, |r| {
            let mut back = JOBS[usize::from(r.job)].inputs.to_vec();
            if r.parts > 1 {
                back.push((CRADLE, r.parts));
            }
            back
        })
    }

    /// 换要发的件。
    pub fn set_job(&mut self, yard: Pos, job: u8) -> bool {
        let known = usize::from(job) < JOBS.len();
        match self
            .yards
            .get_mut(&yard)
            .filter(|y| known && y.run.is_none())
        {
            Some(y) => y.job = job,
            None => return false,
        }
        true
    }

    /// 换拆成几段运。
    pub fn set_parts(&mut self, yard: Pos, parts: u8) -> bool {
        let fits = parts >= 1 && u32::from(parts) <= crate::MAX_PARTS;
        match self
            .yards
            .get_mut(&yard)
            .filter(|y| fits && y.run.is_none())
        {
            Some(y) => y.parts = parts,
            None => return false,
        }
        true
    }

    pub fn view(&self, yard: Pos) -> Option<YardView> {
        self.yards.get(&yard).map(|y| YardView {
            job: y.job,
            parts: y.parts,
            run: y.run,
            stall: y.stall,
        })
    }

    pub fn yards(&self) -> impl Iterator<Item = Pos> + '_ {
        self.yards.keys().copied()
    }

    pub fn take_done(&mut self) -> Vec<Delivery> {
        std::mem::take(&mut self.done)
    }
}
