//! 联机连锁挖掘：服务端按同一规则重算带出的格子，不相连、超限和没有编辑权的一格不动。

use anyhow::Result;
use mw_actions::chain::ChainRules;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

const TICKET: [u8; 32] = [61; 32];
const HERE: ChunkPos = ChunkPos::new(0, 0, 0);
const DIRT: BlockId = BlockId(1);
const NEXT: ChunkPos = ChunkPos::new(1, 0, 0);
/// 只用来看隔壁区块的另一位玩家。
const WATCHER: [u8; 32] = [62; 32];

/// 一条从 x=1 铺到区块东边界的土，隔开一格空当的土，隔壁没授权区块里接着的土。
fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:dirt", 1)).unwrap();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:dirt".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    // 脚下垫一块别的石头：玩家站得住，也不和那排土同类。
    chunk.set(LocalPos::new(0, 0, 0), BlockId(2));
    for x in 1..16 {
        chunk.set(LocalPos::new(x, 1, 0), DIRT);
    }
    chunk.set(LocalPos::new(1, 3, 0), DIRT);
    let mut next = Chunk::default();
    next.set(LocalPos::new(0, 1, 0), DIRT);
    store.begin_batch();
    store.put(HERE, &chunk);
    store.put(NEXT, &next);
    store.flush()?;
    Ok(blocks)
}

async fn dig(limit: Option<u16>) -> Result<(Vec<u8>, BlockId, BlockId)> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HERE)?;
    grants.grant(hash_ticket(&WATCHER), PlayerId(8), 1, NEXT)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    if let Some(limit) = limit {
        auth.set_chain_rules(ChainRules {
            limit,
            ..ChainRules::ON
        })?;
    }
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let client_addr = server.local_addr();
    let client = LiveClient::new(client_addr, Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(server.run());
    let cmd = AuthorityCommand::BreakChain {
        pos: [1, 1, 0],
        face: 2,
        expect_chunk_rev: 0,
    };
    client.submit_command(Mode::Tcp, OpId(1), &cmd).await?;
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(10), HERE, None, &blocks, None)
        .await?;
    let chunk = &view.scene().chunk;
    let left = (1..16u8)
        .filter(|&x| chunk.get(LocalPos::new(x, 1, 0)) == DIRT)
        .collect();
    let apart = chunk.get(LocalPos::new(1, 3, 0));
    let watcher = LiveClient::new(client_addr, Trust::Pinned(id.fingerprint()), WATCHER);
    let (_, _, view) = watcher
        .fetch_scene(Mode::Tcp, OpId(20), NEXT, None, &blocks, None)
        .await?;
    let beyond = view.scene().chunk.get(LocalPos::new(0, 1, 0));
    task.abort();
    Ok((left, apart, beyond))
}

#[tokio::test]
async fn the_server_picks_the_cells_itself_and_stops_at_its_limit() -> Result<()> {
    let (left, apart, _) = dig(Some(8)).await?;
    assert_eq!(left, (9..16).collect::<Vec<_>>());
    assert_eq!(apart, DIRT, "不相连的不动");
    Ok(())
}

#[tokio::test]
async fn cells_the_player_may_not_edit_stay() -> Result<()> {
    let (left, apart, beyond) = dig(Some(64)).await?;
    assert!(left.is_empty(), "{left:?}");
    assert_eq!((apart, beyond), (DIRT, DIRT));
    Ok(())
}

#[tokio::test]
async fn a_server_without_the_rule_breaks_one_cell() -> Result<()> {
    let (left, ..) = dig(None).await?;
    assert_eq!(left, (2..16).collect::<Vec<_>>());
    Ok(())
}

async fn dig_drops(tile_drops: bool) -> Result<(Vec<u8>, usize)> {
    use mw_network::authority::CommandPerm;
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HERE)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Creative]);
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    auth.set_chain_rules(ChainRules {
        limit: 8,
        ..ChainRules::ON
    })?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(server.run());
    let flag = if tile_drops { "true" } else { "false" };
    client
        .submit_server_command(Mode::Tcp, OpId(1), &format!("/gamerule doTileDrops {flag}"))
        .await?;
    let cmd = AuthorityCommand::BreakChain {
        pos: [1, 1, 0],
        face: 2,
        expect_chunk_rev: 0,
    };
    client.submit_command(Mode::Tcp, OpId(2), &cmd).await?;
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(10), HERE, None, &blocks, None)
        .await?;
    let left = (1..16u8)
        .filter(|&x| view.scene().chunk.get(LocalPos::new(x, 1, 0)) == DIRT)
        .collect();
    let drop_total = view.drops().map(|d| d.count as usize).sum();
    task.abort();
    Ok((left, drop_total))
}

#[tokio::test]
async fn do_tile_drops_false_suppresses_chain_mine_drops() -> Result<()> {
    let (left_on, drops_on) = dig_drops(true).await?;
    assert_eq!(left_on, (9..16).collect::<Vec<_>>());
    assert!(
        drops_on >= 8,
        "expected chain drops when enabled, got {drops_on}"
    );

    let (left_off, drops_off) = dig_drops(false).await?;
    assert_eq!(left_off, (9..16).collect::<Vec<_>>());
    assert_eq!(
        drops_off, 0,
        "doTileDrops=false must suppress chain drops too"
    );
    Ok(())
}
