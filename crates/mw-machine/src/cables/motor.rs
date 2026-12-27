//! 单机电机：贴着机器、自己接着电缆的一格。它带的那台机器新开的批次快一些，功率不变，
//! 所以每批少耗电。一台电机只带一台机器，一台机器只认最好的那台电机；绝缘级别低于
//! 机器要求的电机带不动它。靠传动轴转的机器没接电缆，电机帮不上忙。
//!
//! 结果只由方块摆法决定，不入档：每次重新接线后按当时的世界重算。

use super::marks::Marks;
use super::skeleton::CableIndex;
use super::CableMap;
use crate::Factory;
use mw_world::{BlockId, BlockPos, Face};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Motor {
        pct: u32,
        class: u8,
    },
    /// 热机器：装它旁边的电机至少要这个绝缘级别。
    Hot(u8),
}

pub(super) type Motors = Marks<Kind>;

impl Motors {
    pub(super) fn is_motor_at(&self, pos: BlockPos) -> bool {
        matches!(self.at.get(&pos), Some(Kind::Motor { .. }))
    }
}

impl CableMap {
    /// 登记一种单机电机：带的机器快 `pct`%，绝缘级别 `class`。
    pub fn register_motor_unit(&mut self, block: BlockId, pct: u32, class: u8) {
        self.layout = None;
        self.motors.kinds.insert(block, Kind::Motor { pct, class });
    }

    /// 登记一种热机器：装它旁边的电机绝缘级别不能低于 `class`。
    pub fn register_hot_machine(&mut self, block: BlockId, class: u8) {
        self.layout = None;
        self.motors.kinds.insert(block, Kind::Hot(class));
    }

    /// 发光变体和原方块按同一种电机、热机器或电镀件算。
    pub(crate) fn alias_motor(&mut self, base: BlockId, variant: BlockId) {
        if self.motors.alias(base, variant)
            | self.plating.alias(base, variant)
            | self.tooling.alias(base, variant)
        {
            self.layout = None;
        }
    }
}

impl Factory {
    /// 按这次接线结果给机器配电机。
    pub(super) fn bind_motors(&mut self, cables: &CableIndex) {
        if self.cables.motors.kinds.is_empty() {
            return;
        }
        let touches = |p: BlockPos| {
            Face::ALL
                .iter()
                .any(|&f| cables.get(p.neighbor(f)).is_some())
        };
        let parts = &self.cables.motors.at;
        let mut motors: Vec<(u32, BlockPos, u8)> = parts
            .iter()
            .filter_map(|(&p, &k)| match k {
                Kind::Motor { pct, class } if touches(p) => Some((pct, p, class)),
                _ => None,
            })
            .collect();
        motors.sort_by_key(|&(pct, pos, _)| (std::cmp::Reverse(pct), pos));
        let mut boost = BTreeMap::new();
        let mut taken = BTreeSet::new();
        for (pct, pos, class) in motors {
            let found = Face::ALL.iter().find_map(|&f| {
                let next = pos.neighbor(f);
                let id = self.machines.machine_at(next)?;
                let home = self.machines.bodies.home(next).unwrap_or(next);
                let cabled = touches(home) || self.machines.bodies.cells(home).any(touches);
                let need = match parts.get(&home) {
                    Some(Kind::Hot(need)) => *need,
                    _ => 1,
                };
                (cabled && class >= need && !taken.contains(&id)).then_some(id)
            });
            if let Some(id) = found {
                taken.insert(id);
                boost.insert(id, pct);
            }
        }
        for (id, _) in self.machines.attachments() {
            let pct = boost.get(&id).copied().unwrap_or(0);
            self.plant.machine_mut(id).set_motor_boost(pct);
        }
    }
}
