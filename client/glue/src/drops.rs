//! 轻量掉落物同步帧（`MWD2`）到 `mw-play` 平滑接收结构的薄换算与吸物箱过期判定。

use crate::world::Applied;
use mw_items::ItemRegistry;
use mw_net::DropFrame;
use mw_network::authority::{DropFeedEntry, DropFeedEvent as NetDropEvent};
use mw_play::{DropCoverage, DropFeedEvent, DropFeedFrame, DropFeedItem, VoxelGame};
use mw_world::{BlockPos, Coord};

/// 与服务端 `drops_query::tracker::MAX_NEAR_H` 对齐的水平近邻覆盖半径。
const DROP_NEAR_H: u32 = 4;
/// 与服务端 `drops_query::tracker::MAX_NEAR_V` 对齐的竖直近邻覆盖半径。
const DROP_NEAR_V: u32 = 3;
/// 普通世界掉落物的默认参考系标识。
const WORLD_FRAME: &str = "base:world";

/// 把一帧服务端 `MWD2` 掉落物载荷换算并应用到游戏世界。
///
/// 若当前打开着吸物箱且本帧存在移除或拾取事件，返回 [`Applied::BoxStale`] 触发箱子内容重取。
pub(crate) fn apply_drop_frame(
    game: &mut VoxelGame,
    frame: DropFrame,
    open_box: Option<BlockPos>,
) -> Applied {
    if frame.viewer_id != 0 {
        game.set_drop_viewer_id(frame.viewer_id);
    }
    let coverage = Some(player_coverage(game));
    if frame.unchanged && !frame.full {
        game.set_drop_feed_active(true, coverage);
        return Applied::Done;
    }
    #[cfg(feature = "factory")]
    let box_stale = open_box.is_some_and(|at| {
        game.is_vacuum_chest(at)
            && (!frame.removed.is_empty()
                || frame
                    .events
                    .iter()
                    .any(|ev| matches!(ev, NetDropEvent::Collected { .. })))
    });
    #[cfg(not(feature = "factory"))]
    let box_stale = {
        let _ = open_box;
        false
    };
    let (catalog, _) = game.shared_catalog();
    let converted = convert_frame(frame, coverage, &catalog);
    game.apply_remote_drop_feed(converted);
    if box_stale {
        Applied::BoxStale
    } else {
        Applied::Done
    }
}

fn player_coverage(game: &VoxelGame) -> DropCoverage {
    let feet = game.player().body.pos;
    let center = BlockPos::new(
        feet.x.floor() as Coord,
        feet.y.floor() as Coord,
        feet.z.floor() as Coord,
    )
    .chunk();
    DropCoverage {
        center,
        radius_h: DROP_NEAR_H,
        radius_v: DROP_NEAR_V,
    }
}

fn convert_frame(
    frame: DropFrame,
    coverage: Option<DropCoverage>,
    catalog: &ItemRegistry,
) -> DropFeedFrame {
    let DropFrame {
        dim,
        now_ms,
        rev,
        full,
        items,
        upserts,
        removed,
        events,
        ..
    } = frame;
    let upserts = upserts
        .into_iter()
        .map(|entry| convert_entry(entry, &items, &dim, now_ms, rev))
        .collect();
    let events = events
        .into_iter()
        .map(|ev| convert_event(ev, &items, catalog))
        .collect();
    DropFeedFrame {
        full,
        version: rev,
        time_ms: now_ms,
        coverage,
        upserts,
        removed,
        events,
    }
}

fn convert_entry(
    entry: DropFeedEntry,
    items: &[String],
    dim: &str,
    time_ms: u64,
    version: u64,
) -> DropFeedItem {
    let (space_id, frame, local_pos_mm) = match entry.space {
        Some(space) => (Some(space.space_id), space.frame, space.local_pos_mm),
        None => (None, WORLD_FRAME.to_owned(), entry.pos_mm),
    };
    let item = items
        .get(entry.item_slot as usize)
        .cloned()
        .unwrap_or_default();
    DropFeedItem {
        id: entry.id,
        pos_mm: entry.pos_mm,
        local_pos_mm,
        vel: entry.vel_mm_s.map(|v| v as f32 / 1000.0),
        item,
        count: entry.count,
        age_ms: entry.age_ms,
        delay_ms: 0,
        flags: entry.flags,
        impact_speed: entry.impact_mm_s.map_or(0.0, |v| f32::from(v) / 1000.0),
        dim: dim.to_owned(),
        space_id,
        frame,
        time_ms,
        version,
    }
}

fn convert_event(
    event: NetDropEvent,
    frame_items: &[String],
    catalog: &ItemRegistry,
) -> DropFeedEvent {
    match event {
        NetDropEvent::Collected {
            drop_id,
            collector_id,
            from_pos_mm,
            item_slot,
            count,
            ..
        } => {
            let item_id = frame_items
                .get(item_slot as usize)
                .and_then(|raw| catalog.id(raw.strip_prefix("base:").unwrap_or(raw)))
                .map_or(u32::MAX, |id| id.0);
            DropFeedEvent::Collected {
                id: drop_id,
                collector_id,
                from_pos: from_pos_mm.map(|n| n as f64 / 1000.0),
                item_id,
                count,
            }
        }
        NetDropEvent::Merged {
            survivor_id,
            absorbed_id,
            pos_mm,
            ..
        } => DropFeedEvent::Merged {
            survivor_id,
            absorbed_id,
            pos: pos_mm.map(|n| n as f64 / 1000.0),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_network::authority::DropSpaceRef;

    #[test]
    fn converts_space_entry_and_events_with_catalog_lookup() {
        let (catalog, _) = mw_play::base_items().expect("base items");
        let stone = catalog.id("stone").expect("stone item");
        let frame = DropFrame {
            viewer_id: 7,
            dim: "base:overworld".to_owned(),
            now_ms: 12_345,
            rev: 9,
            event_seq: 3,
            full: true,
            active_moving: true,
            unchanged: false,
            items: vec!["base:stone".to_owned()],
            upserts: vec![DropFeedEntry {
                id: 11,
                item_slot: 0,
                count: 5,
                pos_mm: [10_500, 20_000, -3_250],
                vel_mm_s: [100, -2_500, 0],
                age_ms: 850,
                flags: 0x04,
                impact_mm_s: Some(1_750),
                space: Some(DropSpaceRef {
                    space_id: 4,
                    frame: "space:4".to_owned(),
                    local_pos_mm: [1_000, 2_000, 3_000],
                }),
            }],
            removed: vec![2],
            events: vec![
                NetDropEvent::Collected {
                    seq: 2,
                    drop_id: 2,
                    collector_id: 7,
                    from_pos_mm: [500, 1_000, 1_500],
                    space_id: None,
                    item_slot: 0,
                    count: 3,
                },
                NetDropEvent::Merged {
                    seq: 3,
                    survivor_id: 11,
                    absorbed_id: 12,
                    pos_mm: [10_500, 20_000, -3_250],
                    space_id: Some(4),
                },
            ],
        };
        let converted = convert_frame(frame, None, &catalog);
        assert!(converted.full);
        assert_eq!(converted.version, 9);
        assert_eq!(converted.time_ms, 12_345);
        assert_eq!(converted.removed, vec![2]);
        assert_eq!(converted.upserts[0].space_id, Some(4));
        assert_eq!(converted.upserts[0].frame, "space:4");
        assert_eq!(converted.upserts[0].local_pos_mm, [1_000, 2_000, 3_000]);
        assert_eq!(converted.upserts[0].vel, [0.1, -2.5, 0.0]);
        assert_eq!(converted.upserts[0].impact_speed, 1.75);
        assert_eq!(
            converted.events[0],
            DropFeedEvent::Collected {
                id: 2,
                collector_id: 7,
                from_pos: [0.5, 1.0, 1.5],
                item_id: stone.0,
                count: 3,
            }
        );
        assert_eq!(
            converted.events[1],
            DropFeedEvent::Merged {
                survivor_id: 11,
                absorbed_id: 12,
                pos: [10.5, 20.0, -3.25],
            }
        );
    }
}
