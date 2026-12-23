//! 一座发射场的只读状态，给窗口和画面用。

use mw_launch::{PadView, Phase};
use mw_world::BlockPos;

use crate::site::{at, key, LaunchSite};

/// 停着的原因，只报最先要解决的一条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteStall {
    /// 附近没有塔架。
    NoTower,
    /// 附近没有转运坞。
    NoDock,
    /// 附近没有发射控制台。
    NoDesk,
    /// 控制台供电不够。
    Power,
    /// 回来的东西还没取走，不出下一枚。
    BayFull,
    /// 转运坞里没有火箭。
    NoRocket,
    /// 储罐空了，加注停着。
    NoFuel,
    /// 加满了，等人按发射。
    Held,
}

/// 一座发射场的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteView {
    /// 发射台在哪。
    pub pad: BlockPos,
    /// 发射台的朝向，0 北、1 东、2 南、3 西。
    pub turn: u8,
    /// 转运坞在哪、朝哪。
    pub dock: Option<(BlockPos, u8)>,
    /// 停着的原因；正常为 `None`。
    pub stall: Option<SiteStall>,
    /// 台上、车上和天上的情况。
    pub state: PadView,
}

impl LaunchSite {
    /// `pos` 处的发射台或配套所在那座发射场的状态；没管到发射台的配套为 `None`。
    pub fn view(&self, pos: BlockPos) -> Option<SiteView> {
        let pad = self.pad_of(pos)?;
        let kit = self.kits.get(&key(pad))?;
        let state = self.launches.view(key(pad))?;
        let stall = if kit.tower.is_none() {
            Some(SiteStall::NoTower)
        } else if kit.dock.is_none() {
            Some(SiteStall::NoDock)
        } else if kit.desk.is_none() {
            Some(SiteStall::NoDesk)
        } else if kit.desk.is_some_and(|d| !d.1) {
            Some(SiteStall::Power)
        } else {
            match state.phase {
                Phase::Empty if !state.bay.is_empty() => Some(SiteStall::BayFull),
                Phase::Empty if self.launches.wants_rocket(key(pad)) => Some(SiteStall::NoRocket),
                Phase::Fuel { .. } if state.tank == 0 => Some(SiteStall::NoFuel),
                Phase::Count { .. } if state.hold && !state.go => Some(SiteStall::Held),
                _ => None,
            }
        };
        let turn = |p| self.parts.get(&p).map_or(0, |part| part.1);
        Some(SiteView {
            pad,
            turn: turn(key(pad)),
            dock: kit.dock.map(|d| (at(d), turn(d))),
            stall,
            state,
        })
    }
}
