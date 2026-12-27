//! 机床车间接进世界：看每台机床四周挨着什么，定它的布局。时间怎么算在 `mw_tolerance`。
//!
//! 结果只由方块摆法决定，不入档。

use super::marks::Marks;
use super::CableMap;
use crate::Factory;
use mw_tolerance::Layout;
use mw_world::{BlockId, Face};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Tool {
    kind: u8,
    /// 这台的工时要算搬运和换产；车床只当邻居，旧配方节拍不变。
    timed: bool,
}

pub(super) type Tooling = Marks<Tool>;

/// 平面磨床和模锻机的种类号：磨床挨着锻压会受振。
const GRINDER: u8 = 3;
const PRESS: u8 = 5;

const AROUND: [Face; 4] = [Face::PosX, Face::NegX, Face::PosZ, Face::NegZ];

impl CableMap {
    /// 登记一种机床。`kind` 相同的算同一种；`timed` 的机床工时随布局变。
    pub fn register_machine_tool(&mut self, block: BlockId, kind: u8, timed: bool) {
        self.layout = None;
        self.tooling.kinds.insert(block, Tool { kind, timed });
    }
}

impl Factory {
    /// 按当前摆法给机床记布局。
    pub(super) fn bind_tooling(&mut self) {
        let at = &self.cables.tooling.at;
        let mut found = Vec::new();
        for (&home, tool) in at {
            let (true, Some(id)) = (tool.timed, self.machines.machine_at(home)) else {
                continue;
            };
            let mut layout = Layout::default();
            for next in AROUND.iter().filter_map(|&f| at.get(&home.neighbor(f))) {
                layout.shaken |= tool.kind == GRINDER && next.kind == PRESS;
                if next.kind == tool.kind {
                    layout.grouped = true;
                } else {
                    layout.feeds_next = true;
                }
            }
            found.push((id, layout));
        }
        for (id, layout) in found {
            self.plant.machine_mut(id).layout = Some(layout);
        }
    }
}
