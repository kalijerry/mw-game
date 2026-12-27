//! 区块流式加载诊断追踪测试：阶段流转、等待上传确认与未开启开销。

use mw_stream::{ChunkStreamer, StreamChunkStage, StreamConfig, StreamDiagEvent};
use mw_world::{
    BlockDef, BlockId, BlockPos, Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct SolidLayer;
impl ChunkSource for SolidLayer {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        let mut c = Chunk::default();
        if pos.y == 0 {
            for x in 0..16 {
                for z in 0..16 {
                    c.set(mw_world::LocalPos::new(x, 0, z), BlockId(1));
                }
            }
        }
        c
    }
}

fn make_streamer(radius_h: i32, radius_v: i32) -> ChunkStreamer {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 2,
        radius_h,
        radius_v,
        ..StreamConfig::default()
    };
    ChunkStreamer::new(
        Arc::new(SolidLayer),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    )
}

#[test]
fn tracks_wait_upload_and_transitions_to_shown_after_mark_uploaded() {
    let mut s = make_streamer(2, 1);
    s.set_diag_enabled(true);
    let mut uploaded_any = false;
    let mut saw_wait_upload = false;
    let target = ChunkPos::new(0, 0, 0);
    for _ in 0..500 {
        let out = s.update(BlockPos::new(8, 8, 8));
        if !out.meshes.is_empty() {
            if s.chunk_stage_at(target).stage == StreamChunkStage::WaitUpload {
                saw_wait_upload = true;
            }
            let keys: Vec<_> = out.meshes.iter().map(|m| m.key).collect();
            s.mark_uploaded(&keys);
            uploaded_any = true;
        }
        if uploaded_any && s.chunk_stage_at(target).stage == StreamChunkStage::Shown {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(uploaded_any, "expected at least one solid mesh");
    assert!(saw_wait_upload || s.chunk_stage_at(target).stage == StreamChunkStage::Shown);
    let info = s.chunk_stage_at(target);
    assert_eq!(info.stage, StreamChunkStage::Shown);
    assert!(s
        .drain_diag_events()
        .contains(&StreamDiagEvent::Stage(target, StreamChunkStage::WaitMesh)));
    assert!(info.total_us > 0);
    assert!(info.steps_us[StreamChunkStage::WaitUpload.index()].is_some());
}

#[test]
fn diag_pipeline_skips_unrequested_and_has_minimal_disabled_overhead() {
    let mut s = make_streamer(3, 1);
    assert!(!s.diag_enabled());
    let start = Instant::now();
    for _ in 0..50 {
        s.update(BlockPos::new(8, 8, 8));
    }
    assert!(start.elapsed() < Duration::from_secs(5));
    let info = s.chunk_stage_at(ChunkPos::new(50, 0, 50));
    assert_eq!(info.stage, StreamChunkStage::Unrequested);
    assert_eq!(info.stuck_us, 0);
}

#[test]
fn remote_insert_empty_and_events_track_without_regressing_shown() {
    let mut s = make_streamer(2, 1);
    s.set_diag_enabled(true);

    let remote = ChunkPos::new(0, 0, 0);
    let mut solid = Chunk::default();
    solid.set(mw_world::LocalPos::new(0, 0, 0), BlockId(1));
    s.insert_remote(remote, solid);
    assert_eq!(s.chunk_stage_at(remote).stage, StreamChunkStage::WaitLight);

    let empty = ChunkPos::new(1, 0, 0);
    s.insert_remote(empty, Chunk::default());
    assert_eq!(s.chunk_stage_at(empty).stage, StreamChunkStage::Shown);

    s.mark_diag_shown(remote);
    s.revoke(remote);
    let events = s.drain_diag_events();
    assert!(events.contains(&StreamDiagEvent::Stage(remote, StreamChunkStage::WaitLight)));
    assert!(events.contains(&StreamDiagEvent::Stage(empty, StreamChunkStage::Shown)));
    assert!(events.contains(&StreamDiagEvent::Stage(remote, StreamChunkStage::Shown)));
    assert!(events.contains(&StreamDiagEvent::Removed(remote)));
    assert!(s.drain_diag_events().is_empty());
}

#[test]
fn evicting_local_timers_never_reports_unloading_to_the_session() {
    let mut s = make_streamer(32, 6);
    s.set_diag_enabled(true);
    let origin = ChunkPos::new(0, 0, 0);
    for i in 0..6_300 {
        s.mark_diag_shown(ChunkPos::new(i, 0, 0));
    }
    assert_eq!(
        s.chunk_stage_at(origin).stage,
        StreamChunkStage::Unrequested
    );
    let events = s.drain_diag_events();
    assert_eq!(events.len(), 6_300);
    assert!(!events.contains(&StreamDiagEvent::Removed(origin)));
    // 即便计时缓存已没有这一项，真正撤销时上层仍要收到通知。
    s.revoke(origin);
    assert!(s
        .drain_diag_events()
        .contains(&StreamDiagEvent::Removed(origin)));
}
