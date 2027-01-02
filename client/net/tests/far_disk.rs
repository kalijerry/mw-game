//! 用权威地表记录验证无种子缓存的隔离、失效和多服淘汰。
use anyhow::{Context, Result};
use mw_net::far::{Disk, Key, Reply};
use mw_net::{NetSession, PlayerPose, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{
        create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
        NewWorldSpec, PlayerMove,
    },
    identity::Identity,
    Mode, Server,
};
use mw_world::BlockPos;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[test]
fn desktop_session_lends_its_live_connection_only_when_seed_is_private() -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("world");
    let mut spec = NewWorldSpec::new(125);
    spec.preset = mw_worldgen::FLAT_PRESET.into();
    spec.packs = Some(Vec::new());
    let [x, y, z] = create_world_with(&path, &spec)?;
    let spawn = [-1, 0, 2].map(|d| BlockPos::new(x, y + d, z).chunk());
    let ticket = [20; 32];
    let id = Identity::load_or_create(&dir.path().join("cert"))?;
    let mut blocks = mw_world::Registry::new();
    mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
    let blocks = Arc::new(blocks);
    for share in [false, true] {
        let mut grants = AuthorityGrants::for_owner(&ticket, "builder", spawn.into())?;
        grants.set_share_seed(share);
        let auth = AuthorityService::open(AuthorityConfig::from_saved(&path, grants))?;
        let server = rt
            .block_on(Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id))?
            .with_authority(auth.clone());
        let cfg = RemoteConfig {
            addr: server.local_addr(),
            trust: Trust::Pinned(id.fingerprint()),
            ticket,
            mode: Mode::Tcp,
            expected_packs: auth.requirements().clone(),
            appearance_pack: None,
        };
        let task = rt.spawn(server.run());
        let session = NetSession::connect(cfg, blocks.clone());
        let end = Instant::now() + Duration::from_secs(20);
        let mut spawned = false;
        loop {
            for event in session.poll_events() {
                if let SessionEvent::Spawn { feet } = event {
                    spawned = true;
                    session.set_pose(Some(PlayerPose {
                        feet,
                        ..Default::default()
                    }));
                }
            }
            if spawned {
                assert_eq!(session.far_land().is_some(), share);
                let link = session.chunk_source().far_link();
                if share {
                    assert!(link.is_none());
                    break;
                }
                let link = link.context("无种子会话缺远景连接")?;
                assert_eq!(link.server(), format!("pin:{}", id.fingerprint()));
                if let Ok((cursor, _)) = link.watch(0) {
                    assert_ne!(cursor, 0);
                    let key = Key {
                        at: [-1, -1],
                        step: 16,
                    };
                    let Reply::Tile(tile) = link.fetch(key, None)? else {
                        anyhow::bail!("首张瓦片缺失")
                    };
                    assert!(matches!(
                        link.fetch(key, Some(Arc::new(tile)))?,
                        Reply::Current
                    ));
                    break;
                }
            }
            anyhow::ensure!(Instant::now() < end, "客户端等待远景握手超时");
            auth.tick()?;
            std::thread::sleep(Duration::from_millis(30));
        }
        drop(session);
        task.abort();
        auth.close();
    }
    Ok(())
}

#[test]
fn verified_tiles_are_partitioned_by_identity_and_dimension() -> Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("world");
    let mut spec = NewWorldSpec::new(248);
    spec.preset = mw_worldgen::FLAT_PRESET.into();
    spec.packs = Some(Vec::new());
    let [x, y, z] = create_world_with(&path, &spec)?;
    let spawn = [-1, 0, 2].map(|d| BlockPos::new(x, y + d, z).chunk());
    let ticket = [49; 32];
    let mut grants = AuthorityGrants::for_owner(&ticket, "builder", spawn.into())?;
    grants.set_share_seed(false);
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&path, grants))?;
    let c = LiveClient::local(auth.clone(), ticket);
    let key = Key {
        at: [-1, -1],
        step: 16,
    };
    let tile = rt.block_on(async {
        let (_, init) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
        c.update_presence(
            Mode::Tcp,
            PlayerMove {
                lease: init.lease,
                sequence: 1,
                pose: Some(init.pose),
            },
        )
        .await?;
        let Reply::Tile(t) = c.fetch_far(Mode::Tcp, key, None).await? else {
            anyhow::bail!("未取到瓦片")
        };
        anyhow::Ok(t)
    })?;
    auth.close();
    let disk = |id: &str, dim: &str| Disk::new(dir.path().join("cache"), id, dim);
    let first = disk("a", "base:main");
    first.store(&tile)?;
    assert!(disk("b", "base:main").load(key).is_none());
    assert!(disk("a", "base:other").load(key).is_none());
    assert_eq!(first.load(key).context("主维度缓存未命中")?, tile);
    for server in ["b", "c", "d"] {
        disk(server, "base:main").store(&tile)?;
    }
    let b = disk("b", "base:main");
    for server in ["a", "c", "d"] {
        assert!(disk(server, "base:main").load(key).is_some());
    }
    // 让四服的时间戳完全相同，淘汰仍应依照最近使用的先后。
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    for entry in std::fs::read_dir(dir.path().join("cache"))? {
        let path = entry?.path().join("seen");
        if path.is_file() {
            std::fs::File::options()
                .write(true)
                .open(path)?
                .set_modified(old)?;
        }
    }
    disk("e", "base:main").store(&tile)?;
    assert!(b.load(key).is_none());
    for server in ["a", "c", "d", "e"] {
        assert!(disk(server, "base:main").load(key).is_some());
    }
    assert_eq!(first.load(key), Some(tile.clone()));
    first.invalidate()?;
    assert!(first.load(key).is_none());
    assert_eq!(disk("e", "base:main").load(key), Some(tile));
    Ok(())
}
