//! 停工原因：按玩家该先解决什么的顺序只报一条。

use crate::hall::Hall;
use crate::view::Stall;
use mw_plant_line::Res;

impl Hall {
    /// 现在卡在哪。
    pub fn stall(&self, checking: bool) -> Option<Stall> {
        let Some(assessment) = self.assessment.as_ref().filter(|_| self.formed.is_some()) else {
            return Some(match checking || self.formed.is_some() {
                true => Stall::Checking,
                false => Stall::Open,
            });
        };
        if checking {
            return Some(Stall::Checking);
        }
        if let Some(owner) = self.yields_to {
            return Some(Stall::Shared(owner));
        }
        if !assessment.missing.is_empty() {
            return Some(Stall::Conditions);
        }
        if self.power.is_some_and(|p| p < self.demand()) {
            return Some(Stall::Power);
        }
        if self.air.percent() < self.required {
            return Some(match self.open_doors.is_empty() {
                true => Stall::Dirty,
                false => Stall::DoorOpen,
            });
        }
        if !self.sparked.is_empty() {
            return Some(Stall::Spark);
        }
        if !self.shaken.is_empty() {
            return Some(Stall::Shaken);
        }
        if !self.off_lane.is_empty() {
            return Some(Stall::OffLane);
        }
        if !self.exposed.is_empty() {
            return Some(Stall::Exposed);
        }
        if self.line.groups().next().is_none() {
            if self.rigs.switched_off() {
                return Some(Stall::SwitchedOff);
            }
            let lacking = self.rigs.lacking().into_iter().next();
            let trial = (self.trial.left > 0).then_some(Stall::Trial);
            let other = trial.unwrap_or(Stall::NoDevices);
            return Some(lacking.map_or(other, Stall::Module));
        }
        if self.line.groups().any(|(_, g)| g.busy() > 0) {
            return None;
        }
        let ids = || self.line.groups().map(|(id, _)| id);
        // 要出厂的产物堵住会让前后几道一起停，先报它。
        let blocked: Vec<_> = ids().filter_map(|id| self.line.blocked(id)).collect();
        if let Some(&res) = blocked.iter().find(|&&res| !self.line.uses(res)) {
            return Some(Stall::Output(res));
        }
        // 前道堆满多半是因为后道缺料，先说缺什么。
        if let Some(&res) = self.waiting().first() {
            return Some(Stall::Input(res));
        }
        if let Some(&res) = blocked.first() {
            return Some(Stall::Output(res));
        }
        let mut short: Vec<_> = ids().map(|id| self.line.short(id).next()).collect();
        // 有一组料够、也放得下，下一刻就开工。
        match short.iter().any(Option::is_none) {
            true => None,
            false => short.swap_remove(0).map(Stall::Input),
        }
    }

    /// 闲着的工位在等的、厂里自己不产的料，不重复：要玩家送来的就是这些。厂里产的只是还没轮到，不算。
    pub fn waiting(&self) -> Vec<Res> {
        let idle = self.line.groups().filter(|(_, g)| g.busy() == 0);
        let lacking = idle.flat_map(|(id, _)| self.line.wanting(id));
        let mut out = Vec::new();
        for res in lacking.filter(|&res| !self.line.makes(res)) {
            if !out.contains(&res) {
                out.push(res);
            }
        }
        out
    }
}
