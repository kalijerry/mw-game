//! 挂具电镀线接进世界：镀槽朝四个水平方向各试一次，哪个方向上的槽摆得齐就按哪个排程。
//! 规则本身在 `mw_plating`。行车放在槽的正上方。一个配套槽只归一条线。
//!
//! 结果只由方块摆法决定，不入档：每次重新接线后按当时的世界重算。

use super::marks::Marks;
use super::CableMap;
use crate::Factory;
use mw_plating::{plan, Fault, Part};
use mw_world::{BlockId, BlockPos, Face};
use std::cell::RefCell;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// 镀槽或氧化槽；`true` 表示最后要封孔。
    Bath(bool),
    Part(Part),
}

pub(super) type Plating = Marks<Kind>;

const HEADINGS: [Face; 4] = [Face::PosX, Face::NegX, Face::PosZ, Face::NegZ];

impl CableMap {
    /// 登记一种镀槽或氧化槽，`seal` 表示它的工件最后要封孔。
    pub fn register_bath(&mut self, block: BlockId, seal: bool) {
        self.layout = None;
        self.plating.kinds.insert(block, Kind::Bath(seal));
    }

    /// 登记电镀线上的一种配套件。
    pub fn register_bath_part(&mut self, block: BlockId, part: Part) {
        self.layout = None;
        self.plating.kinds.insert(block, Kind::Part(part));
    }
}

fn walk(mut pos: BlockPos, heading: Face, step: i32) -> BlockPos {
    let face = if step < 0 {
        heading.opposite()
    } else {
        heading
    };
    for _ in 0..step.unsigned_abs() {
        pos = pos.neighbor(face);
    }
    pos
}

impl Factory {
    /// 给每个镀槽重新排程。
    pub(super) fn bind_plating(&mut self) {
        if self.cables.plating.kinds.is_empty() {
            return;
        }
        let at = &self.cables.plating.at;
        let mut taken: BTreeSet<BlockPos> = BTreeSet::new();
        let mut found = Vec::new();
        for (&home, &kind) in at {
            let (Kind::Bath(seal), Some(id)) = (kind, self.machines.machine_at(home)) else {
                continue;
            };
            let mut best = Err(Fault::Pretreatment);
            for heading in HEADINGS {
                let used = RefCell::new(Vec::new());
                let result = plan(seal, |step, above| {
                    let floor = walk(home, heading, step);
                    let pos = if above {
                        floor.neighbor(Face::PosY)
                    } else {
                        floor
                    };
                    match at.get(&pos) {
                        Some(&Kind::Part(part)) if !taken.contains(&pos) => {
                            used.borrow_mut().push(pos);
                            Some(part)
                        }
                        _ => None,
                    }
                });
                if result.is_ok() {
                    taken.extend(used.into_inner());
                    best = result;
                    break;
                }
                // 报走得最远的那个方向缺什么。
                if result > best {
                    best = result;
                }
            }
            found.push((id, best));
        }
        for (id, rack) in found {
            self.plant.machine_mut(id).rack = Some(rack);
        }
    }
}
