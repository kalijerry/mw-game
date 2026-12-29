//! 瞬时拓扑上线：节点增删、断面/染色变更或远程接口绑定后立即重算连通性与可用状态。

use std::collections::BTreeSet;

use crate::channels::{Allocation, DeviceKind, Layout, LineKind, Verdict};
use crate::{Cell, DeviceId};

/// 触发瞬时拓扑刷新的单个变更事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopologyEvent {
    /// 放置或替换线缆。
    AddLine {
        /// 线缆格坐标。
        at: Cell,
        /// 线缆类型。
        kind: LineKind,
    },
    /// 拆除线缆。
    RemoveLine {
        /// 线缆格坐标。
        at: Cell,
    },
    /// 放置控制核。
    AddCore {
        /// 控制核格坐标。
        at: Cell,
    },
    /// 拆除控制核。
    RemoveCore {
        /// 控制核格坐标。
        at: Cell,
    },
    /// 新增或移动设备节点。
    AddDevice {
        /// 设备编号。
        id: DeviceId,
        /// 设备种类。
        kind: DeviceKind,
        /// 设备格坐标。
        at: Cell,
    },
    /// 拆除设备节点。
    RemoveDevice {
        /// 设备编号。
        id: DeviceId,
    },
    /// 绑定或重绑远程接口到新的坐标，立即重新判定连通性。
    BindRemote {
        /// 设备编号。
        id: DeviceId,
        /// 设备种类。
        kind: DeviceKind,
        /// 新的接口格坐标。
        at: Cell,
    },
    /// 设置指定格的扳手断面掩码；`0` 表示清除断面。
    SetCut {
        /// 目标格坐标。
        at: Cell,
        /// 六面断面位掩码。
        mask: u8,
    },
    /// 设置或清除指定格的染色编号。
    SetColor {
        /// 目标格坐标。
        at: Cell,
        /// 染色编号；`None` 表示恢复未染色。
        color: Option<u8>,
    },
}

/// 一次瞬时拓扑刷新前后设备可用性的变化摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TopologyDiff {
    /// 新上线（或此前不存在而直接上线）的设备编号，升序。
    pub came_online: Vec<DeviceId>,
    /// 从在线变为离线或被移除的设备编号，升序。
    pub went_offline: Vec<DeviceId>,
    /// 始终在线但跳数发生变化的设备编号及新跳数，升序。
    pub reconnected: Vec<(DeviceId, u32)>,
    /// 刷新前的连通网络数。
    pub net_count_before: usize,
    /// 刷新后的连通网络数。
    pub net_count_after: usize,
    /// 本次刷新后的拓扑版本号。
    pub revision: u64,
}

/// 带缓存与即时重算能力的库网拓扑状态。
#[derive(Clone, Debug)]
pub struct LiveTopology {
    layout: Layout,
    allocation: Allocation,
    revision: u64,
}

impl LiveTopology {
    /// 基于给定布局创建并立即计算一次连通性与通道分配。
    pub fn new(layout: Layout) -> Self {
        let allocation = layout.allocate_nets();
        Self {
            layout,
            allocation,
            revision: 0,
        }
    }

    /// 当前拓扑版本号，每次刷新递增 1。
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// 只读访问底层布局。
    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    /// 只读访问最新分配结果。
    pub const fn allocation(&self) -> &Allocation {
        &self.allocation
    }

    /// 查询某台设备当前是否在线。
    pub fn is_online(&self, id: DeviceId) -> bool {
        self.allocation
            .verdicts
            .get(&id)
            .is_some_and(Verdict::online)
    }

    /// 查询某台设备当前判定结果。
    pub fn verdict(&self, id: DeviceId) -> Option<&Verdict> {
        self.allocation.verdicts.get(&id)
    }

    /// 应用单个变更事件并立即重算拓扑，返回前后差异。
    pub fn apply(&mut self, event: TopologyEvent) -> TopologyDiff {
        self.apply_batch([event])
    }

    /// 批量应用变更事件后立即重算一次拓扑，返回前后差异。
    pub fn apply_batch(&mut self, events: impl IntoIterator<Item = TopologyEvent>) -> TopologyDiff {
        for event in events {
            apply_event(&mut self.layout, event);
        }
        let next = self.layout.allocate_nets();
        self.revision = self.revision.saturating_add(1);
        let diff = diff_allocations(&self.allocation, &next, self.revision);
        self.allocation = next;
        diff
    }
}

fn apply_event(layout: &mut Layout, event: TopologyEvent) {
    match event {
        TopologyEvent::AddLine { at, kind } => {
            layout.lines.insert(at, kind);
        }
        TopologyEvent::RemoveLine { at } => {
            layout.lines.remove(&at);
        }
        TopologyEvent::AddCore { at } => {
            layout.cores.insert(at);
        }
        TopologyEvent::RemoveCore { at } => {
            layout.cores.remove(&at);
        }
        TopologyEvent::AddDevice { id, kind, at } | TopologyEvent::BindRemote { id, kind, at } => {
            layout.devices.insert(id, (kind, at));
        }
        TopologyEvent::RemoveDevice { id } => {
            layout.devices.remove(&id);
        }
        TopologyEvent::SetCut { at, mask } => {
            if mask == 0 {
                layout.cuts.remove(&at);
            } else {
                layout.cuts.insert(at, mask);
            }
        }
        TopologyEvent::SetColor { at, color } => match color {
            Some(c) if c != 0 => {
                layout.colors.insert(at, c);
            }
            _ => {
                layout.colors.remove(&at);
            }
        },
    }
}

fn diff_allocations(before: &Allocation, after: &Allocation, revision: u64) -> TopologyDiff {
    let mut ids = BTreeSet::new();
    ids.extend(before.verdicts.keys().copied());
    ids.extend(after.verdicts.keys().copied());
    let mut came_online = Vec::new();
    let mut went_offline = Vec::new();
    let mut reconnected = Vec::new();
    for id in ids {
        match (before.verdicts.get(&id), after.verdicts.get(&id)) {
            (Some(Verdict::Online { hops: a }), Some(Verdict::Online { hops: b })) => {
                if a != b {
                    reconnected.push((id, *b));
                }
            }
            (Some(Verdict::Online { .. }), _) => went_offline.push(id),
            (_, Some(Verdict::Online { .. })) => came_online.push(id),
            _ => {}
        }
    }
    TopologyDiff {
        came_online,
        went_offline,
        reconnected,
        net_count_before: before.nets.len(),
        net_count_after: after.nets.len(),
        revision,
    }
}
