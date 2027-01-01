//! 对照单机与独服的首批区块。独立测试进程只挂载临时目录中的示例包。

use anyhow::{Context, Result};
use mw_cheats::{LandscapeSelection, WorldOptions};
use mw_network::{
    authority::{
        create_world_with, datapack, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient, NewWorldSpec,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_world::{BlockPos, Chunk, ChunkPos};
use mw_worldgen::landscape::Definition;
use mw_worldgen::versioning::{
    read_landscape, LANDSCAPE_DIGEST, LANDSCAPE_SNAPSHOT, RECORD_GENERATOR_VERSION,
};
use std::{fs, path::Path};

const TICKET: [u8; 32] = [87; 32];

fn copy_pack(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_pack(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

async fn read(
    dir: &Path,
    remote: bool,
    shared: Option<&Definition>,
    pos: ChunkPos,
) -> Result<Chunk> {
    let meta = mw_save::read_world_meta(dir)?;
    let [x, y, z] = meta.spawn.context("没有出生点")?;
    let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
    let mut grants = AuthorityGrants::for_owner(&TICKET, "player", near.into())?;
    grants.set_share_seed(shared.is_some());
    let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, grants))?;
    let temp = tempfile::tempdir()?;
    let mut worker = None;
    let client = if remote {
        let id = Identity::load_or_create(temp.path())?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
            .await?
            .with_authority(auth.clone());
        let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
        worker = Some(tokio::spawn(server.run()));
        client
    } else {
        LiveClient::local(auth.clone(), TICKET)
    };
    let spawn = client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(
        spawn
            .land
            .as_ref()
            .and_then(|land| land.landscape.as_deref()),
        shared
    );
    assert_eq!(spawn.land.is_some(), shared.is_some());
    if let Some(land) = spawn.land {
        assert_eq!(land.seed, meta.seed);
        assert_eq!(land.version, 1);
        assert!(!land.flat);
    }
    let (_, presence) = client
        .update_presence(Mode::Tcp, mw_network::authority::PlayerMove::default())
        .await
        .context("入场")?;
    assert_eq!(presence.pose.feet, spawn.feet);
    let blocks =
        mw_network::save_read::block_registry(meta.names.names().iter().map(String::as_str))?;
    let (_, view) = client
        .fetch_chunks(Mode::Tcp, &[(pos, None)], &blocks)
        .await?
        .pop()
        .context("空回复")?
        .context("取新区块")?;
    let chunk = view.scene().chunk.clone();
    drop(client);
    if let Some(w) = worker {
        w.abort();
    }
    auth.close();
    Ok(chunk)
}

#[tokio::test]
async fn pin_the_selected_pack_before_opening_new_terrain() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("worldgen");
    let pack = root.join("tide");
    copy_pack(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/worldgen/tide")
            .as_path(),
        &pack,
    )?;
    std::env::set_var("MW_WORLDGEN_PACKS", &root);
    let def = datapack::discover(&root)
        .map_err(anyhow::Error::msg)?
        .into_iter()
        .find(|d| d.id == "tide:presets/bay")
        .context("外置包未发现")?;
    let options = WorldOptions {
        landscape: Some(LandscapeSelection {
            id: def.id.clone(),
            digest: def.digest(),
        }),
        ..WorldOptions::default()
    };
    let spec = NewWorldSpec::new(42)
        .with_world_options_text(&options.encode_text())
        .map_err(anyhow::Error::msg)?;
    let damaged = tmp.path().join("damaged");
    create_world_with(&damaged, &spec)?;
    let local = tmp.path().join("local");
    let server = tmp.path().join("server");
    let [x, y, z] = create_world_with(&local, &spec)?;
    let dedicated = NewWorldSpec {
        preset: def.id.clone(),
        ..NewWorldSpec::new(42)
    };
    assert_eq!(create_world_with(&server, &dedicated)?, [x, y, z]);
    let mut conflict = NewWorldSpec::expedition(42);
    conflict.world_options = spec.world_options.clone();
    assert!(create_world_with(&tmp.path().join("fixed"), &conflict).is_err());
    let pos = BlockPos::new(x + 32, y - 1, z).chunk();
    let baseline = read(&local, false, Some(&def), pos).await?;
    let records = mw_save::read_world_meta(&server)?.records;
    assert_eq!(read_landscape(&records).unwrap(), Some(def.clone()));
    assert_eq!(read_landscape(&Default::default()).unwrap(), None);
    for key in [
        LANDSCAPE_DIGEST,
        LANDSCAPE_SNAPSHOT,
        RECORD_GENERATOR_VERSION,
    ] {
        let mut broken = records.clone();
        broken.remove(key);
        assert!(read_landscape(&broken).is_err(), "{key}");
        broken.insert(key.into(), "99".into());
        assert!(read_landscape(&broken).is_err(), "{key}");
    }
    let file = pack.join("worldgen_overrides/presets/bay.json");
    let content = fs::read_to_string(&file)?;
    fs::write(&file, content.replace("74", "103"))?;
    let stale = tmp.path().join("stale");
    assert!(create_world_with(&stale, &spec).is_err());
    assert!(!stale.join("world.txt").exists());
    fs::rename(&pack, tmp.path().join("removed"))?;
    assert!(create_world_with(&stale, &dedicated).is_err());
    let resumed = read(&server, true, Some(&def), pos).await?;
    assert!(baseline.iter().eq(resumed.iter()));
    let private = read(&local, true, None, pos).await?;
    assert!(baseline.iter().eq(private.iter()));

    // 直接破坏离线档，确保实际加载入口也拒绝无效定义。
    mw_save::manage::set_record(&damaged, LANDSCAPE_DIGEST, "bad")?;
    let grants =
        AuthorityGrants::for_owner(&TICKET, "player", [BlockPos::new(x, y, z).chunk()].into())?;
    let result = AuthorityService::open(AuthorityConfig::from_saved(&damaged, grants));
    let error = result.err().context("损坏的预设仍能开服")?;
    assert!(format!("{error:#}").contains("摘要"), "{error:#}");
    Ok(())
}
