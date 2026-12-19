//! 客户端合并规则。

use super::event::Event;
use mw_wire::WireActorDelta;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 生物位姿（毫米与毫度）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    /// 位置。
    pub pos_mm: [i32; 3],
    /// 速度。
    pub vel_mm_s: [i32; 3],
    /// 朝向。
    pub yaw_mdeg: i32,
}

/// 客户端记录的一个实体：当前区块、驻留号、最近应用的发布序号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tracked {
    /// 当前所在区块。
    pub chunk: ChunkPos,
    /// 当前驻留号。
    pub res: u64,
    /// 最近应用事件的发布序号。
    pub seq: u64,
    /// 种类槽位。
    pub kind_slot: u32,
    /// 位姿。
    pub pose: Pose,
}

/// 客户端实体集合。每个区块内事件按修订号有序到达；不同区块的事件可以任意交错。
///
/// 规则（见设计文档）：
/// - `Spawned`：实体不存在，或事件序号大于已记录序号，才应用；
/// - `Moved`：区块与驻留号都匹配，且事件序号大于已记录序号，才应用；
/// - `Removed`：区块与驻留号都匹配才删除。
///
/// 一个实体离开某区块只有两种原因：迁移（同序号在新区块有 `Spawned`，序号更大）或消失
/// （此后不会再有该驻留的出生事件，因为同区块内有序），所以不需要墓碑。
#[derive(Debug, Default)]
pub struct Mirror {
    entities: BTreeMap<u64, Tracked>,
}

impl Mirror {
    /// 空集合。
    pub fn new() -> Self {
        Self::default()
    }

    /// 应用一个事件；返回是否改变了状态。
    pub fn apply(&mut self, e: &Event) -> bool {
        let id = e.id();
        match e.delta {
            WireActorDelta::Spawned {
                kind_slot,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
                ..
            } => {
                if self.entities.get(&id).is_some_and(|t| e.seq <= t.seq) {
                    return false;
                }
                let pose = Pose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                };
                let t = Tracked {
                    chunk: e.chunk,
                    res: e.res,
                    seq: e.seq,
                    kind_slot,
                    pose,
                };
                self.entities.insert(id, t);
                true
            }
            WireActorDelta::Moved {
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
                ..
            } => match self.entities.get_mut(&id) {
                Some(t) if t.chunk == e.chunk && t.res == e.res && e.seq > t.seq => {
                    t.seq = e.seq;
                    t.pose = Pose {
                        pos_mm,
                        vel_mm_s,
                        yaw_mdeg,
                    };
                    true
                }
                _ => false,
            },
            WireActorDelta::Removed { .. } => match self.entities.get(&id) {
                Some(t) if t.chunk == e.chunk && t.res == e.res => {
                    self.entities.remove(&id);
                    true
                }
                _ => false,
            },
        }
    }

    /// 按事件顺序应用一帧。
    pub fn apply_all<'a>(&mut self, events: impl IntoIterator<Item = &'a Event>) {
        for e in events {
            self.apply(e);
        }
    }

    /// 某实体当前状态。
    pub fn get(&self, id: u64) -> Option<&Tracked> {
        self.entities.get(&id)
    }

    /// 全部实体（按编号排序）。
    pub fn iter(&self) -> impl Iterator<Item = (&u64, &Tracked)> {
        self.entities.iter()
    }

    /// 实体数量。
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }
}
