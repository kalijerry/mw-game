//! 额外维度里的农田按自己的维度生长，记录和主维度分开（#3530）。

use super::rig::*;
use anyhow::Result;
use mw_mod_farm::host::{FarmHost, FARM_PLOTS_DOMAIN};
use mw_network::authority::{
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::StateStore;
use mw_save::{ChunkStore, DirStore};
use mw_session::PlayerId;
use mw_world::BlockId;

const RECORDS: [(&str, &str); 4] = [
    ("dimensions", "expedition:deep"),
    ("dim.expedition-deep.generator.version", "1"),
    ("dim.expedition-deep.generator.preset", "standard"),
    ("dim.expedition-deep.spawn", "1 3 1"),
];

#[tokio::test]
async fn a_crop_in_an_extra_dimension_grows_apart_from_the_main_one() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, true, None)?;
    let mut store = DirStore::open(&dir, &blocks)?;
    store.update_meta(|m| {
        for (key, value) in RECORDS {
            m.records.insert(key.into(), value.into());
        }
    })?;
    store.begin_batch();
    store.in_dimension("expedition-deep", |s| s.put(POS, &ground()));
    store.flush()?;
    drop(store);

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give, CommandPerm::Dim]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = TICK_MS;
    cfg.packs = vec![mw_mod_farm::MANIFEST];
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    let r = Rig {
        _home: home,
        dir,
        blocks,
        auth,
        client,
        op: 1000.into(),
    };

    r.client.fetch_spawn(Mode::Tcp).await?;
    r.give("wooden_hoe", 1).await?;
    r.give("seed_wheat", 1).await?;
    r.client
        .submit_server_command(Mode::Tcp, r.next(), "/dim expedition:deep")
        .await?;
    r.client.fetch_spawn(Mode::Tcp).await?;
    r.select(0).await?;
    r.use_block(FIELD).await?;
    r.select(1).await?;
    r.use_block(FIELD).await?;
    r.tick(50)?;
    assert_eq!(r.block((2, 1, 0)).await?, crop(4));

    r.client
        .submit_server_command(Mode::Tcp, r.next(), "/dim base:overworld")
        .await?;
    r.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(r.block((2, 0, 0)).await?, DIRT, "主维度同坐标没被开垦");
    assert_eq!(r.block((2, 1, 0)).await?, BlockId(0));

    r.auth.save_at_boundary(&r.dir)?;
    let mut store = DirStore::open_readonly(&r.dir, &r.blocks)?;
    let plots = |bytes: Option<Vec<u8>>| {
        let mut host = FarmHost::new();
        host.load(bytes.as_deref()).map(|()| host)
    };
    let main = plots(store.read_state(FARM_PLOTS_DOMAIN)?).map_err(anyhow::Error::msg)?;
    let deep = store.in_dimension("expedition-deep", |s| s.read_state(FARM_PLOTS_DOMAIN))?;
    let deep = plots(deep).map_err(anyhow::Error::msg)?;
    assert!(main.cell(bp()).is_none());
    assert!(deep.cell(bp()).is_some());
    Ok(())
}
