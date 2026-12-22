//! 出力优先级调节器：贴着它的电源、储能按所设优先级出力，贴着它的机器按所设档位分电
//! （1＝保电、2＝普通、3＝后台）。设为 0 或拆掉后，电源回到方块默认，机器回到普通档。
//! 一台设备贴着几个调节器时取数值最小的。

use super::{PowerBlocks, Terminal};
use crate::{Factory, PowerClass};
use mw_world::{BlockId, BlockPos, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 调节器能设到的最大值。
pub const MAX_PRIORITY_SETTING: u8 = 3;

const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

#[derive(Default)]
pub(crate) struct Controls {
    block: Option<BlockId>,
    /// 已放下的调节器。
    placed: BTreeSet<BlockPos>,
    /// 改过设置的调节器。
    set: BTreeMap<BlockPos, u8>,
}

fn around(pos: BlockPos) -> impl Iterator<Item = BlockPos> {
    SIDES.into_iter().map(move |d| pos.offset(d))
}

impl Controls {
    /// 作用在 `device` 上的设置；没有为 `None`。
    pub(super) fn at(&self, device: BlockPos) -> Option<u8> {
        if self.set.is_empty() {
            return None;
        }
        around(device)
            .filter_map(|p| self.set.get(&p).copied())
            .min()
    }
}

impl PowerBlocks {
    /// 登记出力优先级调节器方块。
    pub fn register_controller(&mut self, block: BlockId) {
        self.controls.block = Some(block);
    }

    /// `pos` 是否放着调节器。
    pub fn is_controller_at(&self, pos: BlockPos) -> bool {
        self.controls.placed.contains(&pos)
    }

    /// `pos` 处调节器的设置，0 表示不改。
    pub fn controller_setting(&self, pos: BlockPos) -> u8 {
        self.controls.set.get(&pos).copied().unwrap_or(0)
    }

    /// 改过设置的调节器，按位置排序。
    pub(crate) fn controller_settings(&self) -> impl Iterator<Item = (BlockPos, u8)> + '_ {
        self.controls.set.iter().map(|(&p, &v)| (p, v))
    }
}

impl Factory {
    /// 把 `pos` 处的调节器设为 `value`（0 到 3）并立即生效；那里没有调节器时返回 `false`。
    pub fn set_controller(&mut self, pos: BlockPos, value: u8) -> bool {
        if !self.power.is_controller_at(pos) || value > MAX_PRIORITY_SETTING {
            return false;
        }
        if value == 0 {
            self.power.controls.set.remove(&pos);
        } else {
            self.power.controls.set.insert(pos, value);
        }
        around(pos).for_each(|d| self.apply_control(d));
        true
    }

    /// 读档：方块随区块流入，设置先按位置留着。
    pub(crate) fn restore_controller(&mut self, pos: BlockPos, value: u8) {
        self.power
            .controls
            .set
            .insert(pos, value.min(MAX_PRIORITY_SETTING));
    }

    /// 跟上方块变化：记下调节器的增减，并让贴着它们的设备按现在的设置运行。
    pub(crate) fn follow_controls(&mut self, world: &World, events: &[WorldEvent]) {
        let Some(block) = self.power.controls.block else {
            return;
        };
        let mut released = Vec::new();
        let mut moved = false;
        for event in events {
            let controls = &mut self.power.controls;
            match *event {
                WorldEvent::BlockChanged { pos, old, new } if old != new => {
                    moved = true;
                    if new == block {
                        controls.placed.insert(pos);
                    } else if controls.placed.remove(&pos) && controls.set.remove(&pos).is_some() {
                        released.push(pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    moved = true;
                    let origin = c.origin();
                    controls.placed.retain(|p| p.chunk() != c);
                    controls.placed.extend(
                        chunk
                            .iter()
                            .filter(|&(_, b)| b == block)
                            .map(|(l, _)| origin.offset([l.x.into(), l.y.into(), l.z.into()])),
                    );
                    let placed = &controls.placed;
                    controls
                        .set
                        .retain(|p, _| p.chunk() != c || placed.contains(p));
                }
                _ => {}
            }
        }
        if !moved {
            return;
        }
        let near: BTreeSet<BlockPos> = released
            .into_iter()
            .chain(self.power.controls.set.keys().copied())
            .flat_map(around)
            .collect();
        near.into_iter().for_each(|d| self.apply_control(d));
    }

    /// 让 `device` 处的电源、储能或机器按当前设置运行。
    fn apply_control(&mut self, device: BlockPos) {
        let setting = self.power.controls.at(device);
        match self.power.at.get(&device) {
            Some(&Terminal::Source(i, id)) => {
                if let Some(default) = self.power.generators.get(&id).map(|g| g.priority) {
                    let priority = setting.unwrap_or(default);
                    if self.plant.grid().spec().sources[i].priority != priority {
                        self.plant.grid_mut().set_source_priority(i, priority);
                    }
                }
            }
            Some(&Terminal::Store(i, id)) => {
                if let Some(default) = self.power.storages.get(&id).map(|s| s.priority) {
                    let priority = setting.unwrap_or(default);
                    if self.plant.grid().spec().stores[i].priority != priority {
                        self.plant.grid_mut().set_store_priority(i, priority);
                    }
                }
            }
            None => {}
        }
        if let Some(id) = self.machines.machine_at(device) {
            let class = match setting {
                Some(1) => PowerClass::Protected,
                Some(3) => PowerClass::Background,
                _ => PowerClass::Normal,
            };
            if self.plant.machine(id).power_turn().class != class {
                self.plant.machine_mut(id).set_power_class(class);
            }
        }
    }
}
