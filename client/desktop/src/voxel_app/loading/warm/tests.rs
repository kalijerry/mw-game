use super::*;
use crate::voxel_app::{chunk_diag::sync_chunk_diag_with, remote_life::suspends_world};
use mw_local_host::{LocalHost, NewWorldSpec};
use mw_net::optrace::chunks::ChunkStage;
use mw_net::RemoteChunkSource;

#[test]
fn a_hosted_world_has_ground_before_the_loading_screen_leaves() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        packs: Some(crate::headless_host::local_packs().unwrap()),
        ..NewWorldSpec::new(123)
    };
    mw_local_host::create(&dir, &spec).unwrap();
    let host = LocalHost::open(crate::headless_host::host_config(dir).unwrap()).unwrap();
    let packs = mw_play::pack_config_from_requirements(host.requirements()).unwrap();
    let (source, wanted) = RemoteChunkSource::pair();
    let models = mw_scene::voxel::models::Models::default();
    let view = mw_stream::StreamConfig::default();
    let mut game =
        VoxelGame::open_remote(&models, source.clone(), glam::Vec3::ZERO, view, packs).unwrap();
    let session =
        NetSession::connect_local(host.owner_config(), game.registry_arc(), source, wanted);
    let mut warm = Warm::default();
    session.set_chunk_diag_enabled(true);
    game.set_chunk_diag_enabled(true);
    // 调试构建很慢，这里不看超时放行，只看脚下区块确实会到。
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    let mut checked_upload = false;
    loop {
        let step = warm.step(&mut game, &session);
        if !checked_upload {
            if let Some(mesh) = step.update.meshes.first() {
                sync_chunk_diag_with(&mut game, Some(&session), &step.update.meshes, |_| {
                    Vec::new()
                });
                let [x, y, z] = mesh.key;
                let cap = session
                    .chunk_diag()
                    .snapshot(mw_world::ChunkPos::new(x, y, z), 0, 0);
                assert!(cap
                    .chunks
                    .iter()
                    .any(|row| row.pos == mesh.key && row.stage == ChunkStage::WaitUpload));
                checked_upload = true;
            }
        }
        sync_chunk_diag_with(&mut game, Some(&session), &step.update.meshes, |meshes| {
            meshes.iter().map(|m| m.key).collect()
        });
        if game.remote_ready() && step.progress.ready {
            assert!(step.enter);
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{:?}", step.progress);
        std::thread::sleep(Duration::from_millis(16));
    }
    let feet = game.player().body.pos.floor();
    let under = mw_world::BlockPos::new(feet.x as _, feet.y as _, feet.z as _).chunk();
    assert!(game.is_chunk_meshed(under));
    assert!(checked_upload);
    let cap = session.chunk_diag().snapshot_current();
    assert_eq!(cap.radius_h, game.view_distance() as u32);
    assert_eq!(cap.radius_v, game.vertical_view() as u32);
    assert!(cap.traffic.received > 0);
    assert!(cap.chunks.iter().any(|row| row.stage.is_done()));
    assert!(warm.held.iter().any(|a| matches!(a, Applied::Spawned)));
    // 进游戏后照常处理攒下的事件，之后人还得能动、能转头。
    for held in &warm.held {
        if let Applied::Left(SessionEvent::StateChanged(state)) = held {
            if suspends_world(state) {
                game.suspend_remote();
            }
        }
    }
    assert!(game.remote_ready(), "进游戏后世界被挂起了：{:?}", warm.held);
    let yaw = game.player().look.yaw;
    let input = mw_player::FrameInput {
        mouse_delta: glam::Vec2::new(200., 0.),
        ..Default::default()
    };
    // 游戏里每帧收事件、问载具、走一帧；载具回话之前人还不能动。
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while game.player().look.yaw == yaw {
        for event in session.poll_events() {
            apply_world(&mut game, &session, event, None);
        }
        session.ask_vehicles(game.vehicle_ask());
        game.frame(&input, 0.016);
        assert!(std::time::Instant::now() < deadline, "视角转不动");
        std::thread::sleep(Duration::from_millis(16));
    }
    drop(host.close(Some(session), None));
}

/// 等超时进游戏时可能还停在“正在连接”：进场之前的状态不能留到进游戏后。
#[test]
fn a_state_older_than_the_spawn_is_not_replayed() {
    use mw_net::SessionState;
    let mut held = Vec::new();
    let connecting = SessionEvent::StateChanged(SessionState::Connecting);
    hold(&mut held, Applied::Left(connecting));
    hold(&mut held, Applied::Spawned);
    assert!(matches!(held.as_slice(), [Applied::Spawned]), "{held:?}");
}
