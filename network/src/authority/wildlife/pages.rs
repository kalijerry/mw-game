//! 分区快照在缓存中保留驻留和发布序号，在线上用现有生物完整出生帧表示。
use super::wire::*;
use crate::sync::{
    PartEvent, PartPageResult, PartPose, PartSnapshotId, PartSnapshotStore, PartTracked,
};
use mw_session::PlayerId;
use mw_wire::WireActorDelta;
use mw_world::ChunkPos;

pub(super) fn tracked(e: &PartEvent) -> (u64, PartTracked) {
    let WireActorDelta::Spawned {
        id,
        kind_slot,
        pos_mm,
        vel_mm_s,
        yaw_mdeg,
    } = e.delta
    else {
        unreachable!("checked snapshot")
    };
    (
        id,
        PartTracked {
            chunk: e.chunk,
            res: e.res,
            seq: e.seq,
            kind_slot,
            pose: PartPose {
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
            },
        },
    )
}

pub(super) fn event((id, t): (u64, PartTracked)) -> PartEvent {
    PartEvent {
        chunk: t.chunk,
        seq: t.seq,
        res: t.res,
        delta: WireActorDelta::Spawned {
            id,
            kind_slot: t.kind_slot,
            pos_mm: t.pose.pos_mm,
            vel_mm_s: t.pose.vel_mm_s,
            yaw_mdeg: t.pose.yaw_mdeg,
        },
    }
}

pub(super) fn read_page(
    store: &mut PartSnapshotStore,
    player: PlayerId,
    pos: ChunkPos,
    mut c: Cursor,
    limit: usize,
    now: u64,
) -> Part {
    let id = PartSnapshotId(c.token);
    let offset = c.offset as usize;
    let mut events = Vec::new();
    let status = match store.page(id, player, pos, c.sub, offset, limit, now) {
        PartPageResult::Restart => RESTART,
        PartPageResult::NoAccess => DENIED,
        PartPageResult::Page {
            entities,
            next,
            version,
        } => {
            if (c.epoch, c.rev) != (version.stream_epoch, version.rev) || entities.is_empty() {
                RESTART
            } else {
                events = entities.into_iter().map(event).collect();
                if let Some(offset) = next {
                    c.offset = offset as u32;
                    PARTIAL
                } else {
                    store.release(id);
                    c.offset = 0;
                    c.token = 0;
                    SNAPSHOT
                }
            }
        }
    };
    Part {
        pos,
        cursor: c,
        status,
        events,
    }
}
