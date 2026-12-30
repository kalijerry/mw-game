//! 服务端按存档记下的物品键表分配编号，存盘时原样接着记；
//! 已有 `host-item-order` 时，不被 `runtime-meta` 的模块物品子集表覆盖目录。

use anyhow::Result;
use mw_coord::{coord, Coord};
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::authority::{
    create_world, hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants,
    AuthorityService, CommandPerm, LiveClient,
};
use mw_network::save_read::{load_consistent_save, PublishOptions};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_packs::gates::GatesModule;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, Chunk, ChunkPos, Registry, CHUNK_SIZE};
use std::collections::BTreeSet;
use std::path::Path;

const TICKET: [u8; 32] = [9; 32];

fn base_blocks() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg
}

fn spawn_drop_cmd(item: u32, count: u32) -> RawCmd {
    RawCmd {
        target: DROPS_ID.into(),
        player: 1,
        op: 1,
        expected_revision: 0,
        payload: format!("spawn 1000 2000 3000 0 0 0 {item} {count} 0").into_bytes(),
    }
}

fn write_gates_runtime(
    dir: &Path,
    legacy: bool,
    meta: WorldMeta,
    order: Option<&[u8]>,
    drop_item: Option<u32>,
) -> Result<(Registry, ChunkPos)> {
    let reg = base_blocks();
    let pos = ChunkPos::new(0, 0, 0);
    let mut store = if legacy {
        DirStore::create_legacy(dir, &reg, meta)?
    } else {
        DirStore::create_generational(dir, &reg, meta)?
    };
    if !legacy {
        store.begin_batch();
    }
    store.put(pos, &Chunk::default());
    if let Some(bytes) = order {
        store.write_state(mw_items::ORDER_DOMAIN, bytes)?;
    }
    let mut set = ModuleSet::new();
    set.add(GatesModule);
    if drop_item.is_some() {
        set.add(DropsModule);
    }
    let mut world = set.build(WorldConfig::default()).unwrap();
    if let Some(item) = drop_item {
        world.submit(spawn_drop_cmd(item, 1)).unwrap();
    }
    world.save(&mut store).unwrap();
    ChunkStore::flush(&mut store)?;
    Ok((reg, pos))
}

fn read_runtime_item_names(dir: &Path, reg: &Registry) -> Result<Option<Vec<String>>> {
    let mut store = DirStore::open_readonly(dir, reg)?;
    let mut bare = ModuleSet::new().build(WorldConfig::default()).unwrap();
    bare.load(&mut store).unwrap();
    Ok(bare.persisted_names("item").map(<[String]>::to_vec))
}

/// 旧版本的表里有一样本版没有的物品排在最前：存盘后它仍占着原编号，新物品排在后面。
#[test]
fn server_keeps_the_saved_item_order() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let reg = base_blocks();
    let mut store = DirStore::create(tmp.path().to_path_buf(), &reg, WorldMeta::default())?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.write_state(mw_items::ORDER_DOMAIN, b"base:gone_item")?;
    ChunkStore::flush(&mut store)?;
    drop(store);

    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(1), 1, ChunkPos::new(0, 0, 0))?;
    let cfg = AuthorityConfig::new(tmp.path(), grants);
    let auth = AuthorityService::open(cfg)?;
    auth.save_at_boundary(tmp.path())?;

    let mut store = DirStore::open(tmp.path(), &reg)?;
    let bytes = store
        .read_state(mw_items::ORDER_DOMAIN)?
        .unwrap_or_default();
    let saved = mw_items::decode_order(&bytes).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    assert_eq!(saved.first().map(String::as_str), Some("base:gone_item"));
    assert!(saved.len() > 1, "本版的物品接在后面");
    Ok(())
}

/// 挂载 `GatesModule` 且存在基础掉落物（ID 超出 1 项子集表）时，保存并重开后掉落物完整保留。
#[tokio::test]
async fn gates_item_subset_does_not_truncate_saved_base_drops() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let spawn = create_world(&dir, 77)?.map(|v| v as Coord);
    let [cx, cy, cz] = spawn.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(cx, cy, cz);
    {
        let mut store = DirStore::open(&dir, &Registry::new())?;
        store.put(chunk, &Chunk::default());
        store.flush()?;
    }

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, chunk)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::SetBlock]);

    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants.clone()))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), trust.clone(), TICKET);
    let task = tokio::spawn(server.run());

    let set = format!("/setblock {} {} {} base:dirt", spawn[0], spawn[1], spawn[2]);
    client
        .submit_server_command(Mode::Tcp, OpId(1), &set)
        .await?;
    let dig = AuthorityCommand::Break {
        pos: spawn,
        face: 2,
        expect_chunk_rev: 1,
    };
    client.submit_command(Mode::Tcp, OpId(1), &dig).await?;
    auth.save_at_boundary(&dir)?;
    task.abort();
    drop(auth);

    assert_eq!(
        read_runtime_item_names(&dir, &Registry::new())?,
        Some(vec!["base:gate_address_book".to_owned()])
    );
    let saved = load_consistent_save(&dir, &BTreeSet::from([chunk]), &PublishOptions::default())?;
    assert!(saved.item_names.is_empty(), "{:?}", saved.item_names);
    assert_eq!(saved.drops.drops.len(), 1);
    assert!(saved.drops.drops[0].item >= 1);

    let reopened = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(reopened);
    let client = LiveClient::new(server.local_addr(), trust, TICKET);
    let task = tokio::spawn(server.run());
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(2), chunk, None, &Registry::new(), None)
        .await?;
    let drops: Vec<_> = view.drops().map(|d| (d.item, d.count)).collect();
    assert_eq!(drops, vec![("base:dirt".to_owned(), 1)]);
    task.abort();
    Ok(())
}

/// 保留显式 `items.names` 严格拒绝与无 `host-item-order` 时的持久表回退；旧布局同样跳过子集表。
#[test]
fn explicit_items_names_and_orderless_runtime_meta_keep_semantics() -> Result<()> {
    // 1. 显式 `items.names` 即使同时存在 `GatesModule` 与 `host-item-order`，仍原样保留并严格拒开越界掉落。
    let explicit_dir = tempfile::tempdir()?;
    let explicit_meta = WorldMeta {
        records: [("items.names".into(), "base:sand".into())].into(),
        ..WorldMeta::default()
    };
    let (_, pos) = write_gates_runtime(
        explicit_dir.path(),
        false,
        explicit_meta,
        Some(b"base:sand\nbase:dirt"),
        Some(63),
    )?;
    let explicit_save = load_consistent_save(
        explicit_dir.path(),
        &BTreeSet::from([pos]),
        &PublishOptions::default(),
    )?;
    assert_eq!(explicit_save.item_names, vec!["base:sand"]);
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(1), 1, pos)?;
    let err = AuthorityService::open(AuthorityConfig::new(explicit_dir.path(), grants))
        .err()
        .expect("drop outside explicit items.names must fail");
    assert!(err.to_string().contains("missing from item table"), "{err}");

    // 2. 纯 `mw-runtime` 存档无 `items.names` 也无 `host-item-order`，仍回退到 `runtime-meta` 持久表。
    let orderless_dir = tempfile::tempdir()?;
    let (_, pos) = write_gates_runtime(
        orderless_dir.path(),
        false,
        WorldMeta::default(),
        None,
        None,
    )?;
    let orderless_save = load_consistent_save(
        orderless_dir.path(),
        &BTreeSet::from([pos]),
        &PublishOptions::default(),
    )?;
    assert_eq!(orderless_save.item_names, vec!["base:gate_address_book"]);

    // 3. 旧布局存在 `state.host-item-order.mws` 时同样不被 `runtime-meta` 子集表覆盖。
    let legacy_dir = tempfile::tempdir()?;
    let (_, pos) = write_gates_runtime(
        legacy_dir.path(),
        true,
        WorldMeta::default(),
        Some(b"base:stone\nbase:dirt"),
        None,
    )?;
    let legacy_save = load_consistent_save(
        legacy_dir.path(),
        &BTreeSet::from([pos]),
        &PublishOptions::default(),
    )?;
    assert!(legacy_save.item_names.is_empty());
    Ok(())
}
