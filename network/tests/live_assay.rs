//! 联机的条痕板认矿：拿条痕板敲地面，回话里有矿种、方向和深浅。

use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::Coord;
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::time::Duration;

const TICKET: [u8; 32] = [56; 32];
const SPOT: [Coord; 3] = [2, 0, 1];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);

fn blocks() -> Result<Registry> {
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:ore_iron"] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    Ok(blocks)
}

#[tokio::test]
async fn the_streak_plate_points_toward_the_ore() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = blocks()?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: 11,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |at: [Coord; 3], name: &str| {
        let [x, y, z] = at.map(|c| c as u8);
        chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
    };
    for x in 0..16 {
        for z in 0..16 {
            put([x, 0, z], "base:stone");
        }
    }
    put([12, 0, 1], "base:ore_iron");
    store.begin_batch();
    store.put(HOME, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HOME)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    auth.spawn_ticker(Duration::from_millis(50));

    c.submit_server_command(Mode::Tcp, OpId(1), "/give streak_plate 1")
        .await?;
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let want = items.id("streak_plate").context("item")?;
    let slot = inv
        .inv
        .slots()
        .iter()
        .position(|s| s.is_some_and(|s| s.item == want))
        .context("not carried")?;
    let pick = AuthorityCommand::Inv {
        kind: 3,
        slot: u16::try_from(slot)?,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(2), &pick)
        .await
        .context("pick")?;
    let knock = AuthorityCommand::Use {
        pos: SPOT,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(3), &knock)
        .await
        .context("use")?;

    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 16).await?;
    let said: Vec<&str> = chat.messages.iter().map(|m| m.text.as_str()).collect();
    ensure!(
        said.iter().any(|t| t.contains("铁：多半在东边的浅处")),
        "notes: {said:?}"
    );
    Ok(())
}
