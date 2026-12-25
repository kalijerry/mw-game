use super::*;
use mw_local_host::{LocalHost, NewWorldSpec};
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
    // 调试构建很慢，这里不看超时放行，只看脚下区块确实会到。
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    loop {
        let step = warm.step(&mut game, &session);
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
    assert!(warm.held.iter().any(|a| matches!(a, Applied::Spawned)));
    drop(host.close(Some(session), None));
}
