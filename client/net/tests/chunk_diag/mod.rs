//! 真实联机会话里核对区块的收发、乱序到达的流送事件和现场文件。
use super::*;
use mw_net::optrace::chunks::{decode, encode, ChunkStage};
use mw_world::ChunkSource;

#[test]
fn a_late_stream_request_cannot_hide_a_received_or_shown_chunk() {
    let tmp = tempfile::tempdir().unwrap();
    let save = tmp.path().join("save");
    let (source, requests) = RemoteChunkSource::pair();
    let mut game = VoxelGame::open_remote(
        &Models::default(),
        source.clone(),
        Vec3::ZERO,
        mw_stream::StreamConfig {
            radius_h: 1,
            radius_v: 0,
            threads: 1,
            ..Default::default()
        },
        PackConfig::default(),
    )
    .unwrap();
    game.set_chunk_diag_enabled(true);
    create_save(&save, game.registry());
    let id = Identity::load_or_create(&tmp.path().join("id")).unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (addr, _auth, handle) = start_server(&rt, &save, &id, "127.0.0.1:0".parse().unwrap());
    let cfg = RemoteConfig {
        addr,
        trust: Trust::Pinned(id.fingerprint()),
        ticket: TICKET,
        mode: Mode::Tcp,
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
    };
    let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, requests);
    let diag = session.chunk_diag();
    diag.set_enabled(true);
    let timeout = Duration::from_secs(20);
    // 进场先同步读取脚下碰撞。再经区块源异步请求同一块，走真实的批量收发路径。
    wait_for(&session, timeout, |ev| match ev {
        SessionEvent::Spawn { feet } => {
            game.apply_remote_spawn(*feet);
            false
        }
        SessionEvent::ChunkUpdated { pos, .. } => *pos == ORIGIN_CHUNK,
        _ => false,
    });
    assert!(session.chunk_source().try_generate(ORIGIN_CHUNK).is_none());
    wait_for(&session, timeout, |ev| {
        if let SessionEvent::ChunkUpdated { pos, chunk, .. } = ev {
            if *pos == ORIGIN_CHUNK {
                game.apply_remote_chunk(*pos, chunk.clone());
                return true;
            }
        }
        false
    });
    let stats = session.chunk_stats();
    assert!(stats.asked > 0 && stats.received > 0, "{stats:?}");
    let traffic = session.traffic().unwrap().peek("chunks");
    assert!(traffic.received > 0);
    let late = [(ORIGIN_CHUNK, Some(ChunkStage::Requested))];
    diag.apply_updates(&late);
    let cap = decode(&encode(&diag.snapshot_current())).unwrap();
    assert_eq!(cap.traffic.asked, stats.asked);
    assert_eq!(cap.traffic.received, stats.received);
    assert_eq!(cap.traffic.bytes_received, traffic.received);
    assert_eq!(cap.traffic.slowest_us, traffic.slowest.as_micros() as u64);
    assert_eq!(cap.record_at([0; 3]).stage, ChunkStage::Received);

    let deadline = Instant::now() + timeout;
    loop {
        let out = game.loading_stream_step();
        if out.meshes.iter().any(|m| m.key == [0; 3]) {
            game.mark_chunks_uploaded(&[[0; 3]]);
            break;
        }
        assert!(Instant::now() < deadline, "脚下区块没生成网格");
        std::thread::sleep(Duration::from_millis(5));
    }
    use mw_stream::StreamDiagEvent;
    let updates: Vec<_> = game
        .drain_chunk_diag_events()
        .into_iter()
        .map(|e| match e {
            StreamDiagEvent::Stage(pos, stage) => (pos, ChunkStage::from_code(stage.code())),
            StreamDiagEvent::Removed(pos) => (pos, None),
        })
        .collect();
    diag.apply_updates(&updates);
    diag.apply_updates(&late);
    let record = diag.snapshot_current().record_at([0; 3]);
    assert_eq!(record.stage, ChunkStage::Shown);
    assert!(record.steps_us[ChunkStage::Received.index()].is_some());
    assert!(record.steps_us[ChunkStage::WaitUpload.index()].is_some());
    handle.abort();
}

#[test]
fn full_view_preserves_nearby_and_outstanding_rows_across_moves() {
    use mw_net::optrace::chunks::MAX_RECORDS;
    let center = ChunkPos::new(1 << 40, 12, -(1 << 40));
    let diag = mw_net::ChunkDiag::new();
    diag.set_center(center);
    diag.set_radii(32, 6);
    diag.set_enabled(true);
    let targets: Vec<_> = mw_world::ChunkLoader::sorted_offsets(32, 6)
        .into_iter()
        .map(|delta| center.offset(delta))
        .collect();
    assert_eq!(targets.len(), 41_717);
    let waiting = ChunkPos::new(center.x + 8, center.y, center.z);
    let bad = ChunkPos::new(center.x - 8, center.y, center.z);
    for &pos in &targets {
        diag.mark(pos, ChunkStage::Requested);
        if pos == bad {
            diag.mark_failed(pos, "装不上");
        } else {
            diag.mark(pos, ChunkStage::Received);
            let stage = if pos == waiting {
                ChunkStage::WaitMesh
            } else {
                ChunkStage::Shown
            };
            diag.apply_updates(&[(pos, Some(stage))]);
        }
    }
    let cap = decode(&encode(&diag.snapshot_current())).unwrap();
    assert_eq!(cap.chunks.len(), MAX_RECORDS);
    let near = cap.chunks.iter().filter(|c| {
        c.pos[0].abs_diff(center.x) <= 4
            && c.pos[1].abs_diff(center.y) <= 4
            && c.pos[2].abs_diff(center.z) <= 4
            && c.stage == ChunkStage::Shown
    });
    assert_eq!(near.count(), 729);
    let problems = diag.problem_snapshot(0);
    assert_eq!(problems.chunks.len(), 2);
    let stage_at = |p: ChunkPos| cap.record_at([p.x, p.y, p.z]).stage;
    assert_eq!(stage_at(waiting), ChunkStage::WaitMesh);
    assert_eq!(stage_at(bad), ChunkStage::Failed);

    let next = *targets.last().unwrap();
    diag.set_center(next);
    for i in 0..MAX_RECORDS as i64 {
        diag.mark(ChunkPos::new(i, 0, 0), ChunkStage::Requested);
    }
    // 远处已显示的新样本不能挤掉等待中的记录。
    diag.mark(ChunkPos::new(0, 0, 1), ChunkStage::Shown);
    let cap = diag.snapshot_current();
    assert_eq!(cap.record_at(cap.center).stage, ChunkStage::Shown);
    assert_eq!(cap.record_at([0, 0, 1]).stage, ChunkStage::Unrequested);
    assert_eq!(
        cap.record_at([center.x, center.y, center.z]).stage,
        ChunkStage::Unrequested
    );
}
