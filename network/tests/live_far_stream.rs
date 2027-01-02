//! 真实加密连接在无种子模式下订阅远景，换传输后继续同一条建筑差分。
use anyhow::{Context, Result};
use mw_network::{
    authority::{
        create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
        NewWorldSpec, PlayerMove,
    },
    far_stream::{Key, Reply, StreamLimits, Tile, MAX_BYTES},
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use mw_world::BlockPos;

const TOKEN: [u8; 32] = [101; 32];

fn world(path: &std::path::Path) -> Result<(AuthorityConfig, BlockPos)> {
    let mut spec = NewWorldSpec::new(7_923_992_147_103);
    spec.preset = mw_worldgen::FLAT_PRESET.into();
    spec.packs = Some(Vec::new());
    let [x, y, z] = create_world_with(path, &spec)?;
    let floor = BlockPos::new(x, y, z);
    let at = BlockPos::new(x + 2, y + 5, z + 2);
    let spawn = [
        floor.chunk(),
        floor.offset([0, -1, 0]).chunk(),
        floor.offset([0, 2, 0]).chunk(),
        at.chunk(),
    ];
    let mut grants = AuthorityGrants::for_owner(&TOKEN, "builder", spawn.into())?;
    grants.set_share_seed(false);
    grants.set_host(PlayerId(1), true);
    Ok((AuthorityConfig::from_saved(path, grants), at))
}

async fn enter(c: &LiveClient) -> Result<()> {
    let spawn = c.fetch_spawn(Mode::Tcp).await?;
    assert!(spawn.land.is_none());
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
    Ok(())
}

#[tokio::test]
async fn real_server_sends_only_visible_columns_and_appends_materials() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (cfg, at) = world(&dir.path().join("world"))?;
    let grants = cfg.grants.clone();
    let auth = AuthorityService::open(cfg)?;
    auth.set_paused(true);
    let id = Identity::load_or_create(&dir.path().join("identity"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TOKEN);
    let traffic = c.session().traffic();
    let downloaded = || traffic.peek("far_tiles").received;
    let task = tokio::spawn(server.run());
    enter(&c).await?;
    let key = Key {
        at: [at.x.div_euclid(256), at.z.div_euclid(256)],
        step: 4,
    };
    let Reply::Tile(base) = c.fetch_far(Mode::Tcp, key, None).await? else {
        anyhow::bail!("缺首张远景")
    };
    let ground = (mw_worldgen::FLAT_SURFACE, "base:grass");
    assert_eq!(base.sample(at.x, at.z), Some(ground));
    assert_eq!(base.palette(), ["base:grass"]);
    let bytes = base.encode();
    assert!(bytes.len() < 4096);
    let first_size = downloaded();
    assert_eq!(first_size, bytes.len() as u64);
    assert_eq!(Tile::decode(key, &bytes)?, base);
    assert!(Tile::decode(key, &bytes[..bytes.len() - 1]).is_err());
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(Tile::decode(key, &trailing).is_err());
    let mut huge = bytes.clone();
    huge[1..5].copy_from_slice(&(MAX_BYTES as u32 + 1).to_le_bytes());
    assert!(Tile::decode(key, &huge).is_err());
    let mut payload =
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&bytes[5..], MAX_BYTES).unwrap();
    let end = payload.len();
    payload[end - 2..].copy_from_slice(&u16::MAX.to_le_bytes());
    let mut invalid = bytes[..5].to_vec();
    invalid.extend(miniz_oxide::deflate::compress_to_vec_zlib(&payload, 1));
    assert!(Tile::decode(key, &invalid).is_err());
    assert!(matches!(
        c.fetch_far(Mode::Quic, key, Some(&base)).await?,
        Reply::Current
    ));
    let unchanged = downloaded() - first_size;
    assert_eq!(unchanged, 1);
    let edit = |name: &str| format!("/setblock {} {} {} {name}", at.x, at.y, at.z);
    let (cursor, initial) = c.watch_far(Mode::Quic, 0).await?;
    assert!(cursor > 0 && initial.is_empty());
    c.submit_server_command(Mode::Tcp, OpId(1), &edit("base:planks"))
        .await
        .context("放置屋顶")?;
    let (next, changed) = c.watch_far(Mode::Quic, cursor).await?;
    assert!(next > cursor && changed.contains(&key));
    let Reply::Edit(roof) = c.fetch_far(Mode::Quic, key, Some(&base)).await? else {
        anyhow::bail!("缺建筑增量")
    };
    assert_eq!(roof.sample(at.x, at.z), Some((at.y, "base:planks")));
    assert!(roof.palette().starts_with(base.palette()));
    assert_eq!(roof.palette().len(), 2);
    assert_ne!(roof.index(), base.index());
    let roof_size = downloaded() - first_size - unchanged;
    assert!(roof_size < first_size);
    c.submit_server_command(Mode::Quic, OpId(2), &edit("base:air"))
        .await?;
    let (end, changed) = c.watch_far(Mode::Tcp, next).await?;
    assert!(end > next && changed.contains(&key));
    let Reply::Edit(back) = c.fetch_far(Mode::Tcp, key, Some(&roof)).await? else {
        anyhow::bail!("缺拆除增量")
    };
    assert_eq!(back.sample(at.x, at.z), Some(ground));
    assert_eq!(back.palette(), roof.palette());
    let remove_size = downloaded() - first_size - unchanged - roof_size;
    assert!(remove_size < first_size);
    let far = Key {
        at: [-100, 0],
        step: 4,
    };
    assert!(matches!(
        c.fetch_far(Mode::Tcp, far, None).await?,
        Reply::Unavailable
    ));
    grants.set_visible(PlayerId(1), at.chunk(), false)?;
    assert!(matches!(
        c.fetch_far(Mode::Tcp, key, Some(&back)).await?,
        Reply::Unavailable
    ));
    eprintln!(
        "无种子双传输，4096 列首张 {first_size} 字节，复核 {unchanged}，屋顶 {roof_size}，拆除 {remove_size}，调色板 {} → {}，建筑修订 {} → {} → {}",
        base.palette().len(),
        roof.palette().len(),
        base.index().version,
        roof.index().version,
        back.index().version
    );
    task.abort();
    let _ = task.await;
    auth.close();
    Ok(())
}

#[tokio::test]
async fn cold_cache_recovers_resident_roofs_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("world");
    let (cfg, at) = world(&path)?;
    let key = Key {
        at: [at.x.div_euclid(256), at.z.div_euclid(256)],
        step: 4,
    };
    let before = {
        let auth = AuthorityService::open(cfg.clone())?;
        let c = LiveClient::local(auth.clone(), TOKEN);
        enter(&c).await?;
        let Reply::Tile(base) = c.fetch_far(Mode::Tcp, key, None).await? else {
            anyhow::bail!("缺地表")
        };
        let line = format!("/setblock {} {} {} base:planks", at.x, at.y, at.z);
        c.submit_server_command(Mode::Tcp, OpId(1), &line).await?;
        auth.save_at_boundary(&path)?;
        auth.close();
        base
    };
    let auth = AuthorityService::open(cfg)?;
    let c = LiveClient::local(auth.clone(), TOKEN);
    enter(&c).await?;
    let Reply::Tile(after) = c.fetch_far(Mode::Tcp, key, Some(&before)).await? else {
        anyhow::bail!("重启后不能认可旧摘要")
    };
    assert_eq!(after.sample(at.x, at.z), Some((at.y, "base:planks")));
    assert_ne!(after.index().digest, before.index().digest);
    auth.close();
    Ok(())
}

#[tokio::test]
async fn reject_excess_bytes_and_in_flight_before_sending() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (cfg, _) = world(&dir.path().join("world"))?;
    let key = Key {
        at: [-1, -1],
        step: 16,
    };
    for limits in [
        StreamLimits {
            in_flight: 0,
            ..Default::default()
        },
        StreamLimits {
            bytes_per_second: 1,
            ..Default::default()
        },
    ] {
        let mut cfg = cfg.clone();
        cfg.far_limits = limits;
        let auth = AuthorityService::open(cfg)?;
        let c = LiveClient::local(auth.clone(), TOKEN);
        enter(&c).await?;
        assert!(matches!(
            c.fetch_far(Mode::Tcp, key, None).await?,
            Reply::Wait(1..)
        ));
        auth.close();
    }
    Ok(())
}
