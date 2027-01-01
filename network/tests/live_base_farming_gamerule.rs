//! `/gamerule randomTickSpeed` 联机与重启持久化集成测试（纯底座模式）。

use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_network::authority::{
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, FluidSpec, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [73; 32];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
const FARMLAND: [Coord; 3] = [2, 0, 2];
const CROP: [Coord; 3] = [2, 1, 2];

fn make_world(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow!(e))?;
    blocks
        .register(BlockDef::solid("base:dirt", 2))
        .map_err(|e| anyhow!(e))?;
    blocks
        .register(BlockDef::solid("base:grass", 3))
        .map_err(|e| anyhow!(e))?;
    let water_kind = blocks
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            class: mw_world::FluidClass::Water,
            max_flow: 7,
            tick_interval: 2,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .map_err(|e| anyhow!(e))?;
    let water = blocks
        .fluid_block(water_kind, 8)
        .ok_or_else(|| anyhow!("missing water block"))?;
    mw_sandbox::farming_blocks::register_farming_blocks(&mut blocks).map_err(|e| anyhow!(e))?;

    let meta = WorldMeta {
        spawn: Some([0, 1, 0]),
        seed: 31,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let put = |c: &mut Chunk, at: [Coord; 3], name: &str| {
        let [x, y, z] = at.map(|v| v as u8);
        c.set(LocalPos::new(x, y, z), blocks.lookup(name).expect(name));
    };
    for x in 0..8 {
        for z in 0..8 {
            put(&mut chunk, [x, 0, z], "base:dirt");
        }
    }
    put(&mut chunk, FARMLAND, mw_sandbox::farming_blocks::FARMLAND);
    put(&mut chunk, CROP, "base:crop_wheat_s1");
    chunk.set(LocalPos::new(3, 0, 2), water);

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
    Ok(blocks)
}

async fn open_server(dir: &Path, id: &Identity) -> Result<(Arc<AuthorityService>, LiveClient)> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(1), 1, HOME)?;
    grants.grant_commands(PlayerId(1), [CommandPerm::Creative]);
    let mut cfg = AuthorityConfig::new(dir, grants);
    cfg.tick_ms = 50;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    Ok((auth, client))
}

async fn block_name(
    c: &LiveClient,
    op: u64,
    blocks: &Registry,
    pos: [Coord; 3],
) -> Result<Option<String>> {
    let (_, _, view) = c
        .fetch_scene(Mode::Tcp, OpId(op), HOME, None, blocks, None)
        .await?;
    let id = view
        .scene()
        .chunk
        .get(LocalPos::new(pos[0] as u8, pos[1] as u8, pos[2] as u8));
    Ok(blocks.def(id).map(|d| d.name.clone()))
}

#[tokio::test]
async fn gamerule_random_tick_speed_controls_growth_and_persists() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("save");
    let blocks = make_world(&dir)?;
    let id = Identity::load_or_create(&tmp.path().join("id"))?;

    {
        let (auth, client) = open_server(&dir, &id).await?;
        let r = client
            .submit_server_command(Mode::Tcp, OpId(1), "/gamerule randomTickSpeed 0")
            .await?;
        assert!(r.1.message.contains("randomTickSpeed set to 0"));
        for _ in 0..80 {
            auth.tick()?;
        }
        assert_eq!(
            block_name(&client, 2, &blocks, CROP).await?.as_deref(),
            Some("base:crop_wheat_s1")
        );
        auth.save_at_boundary(&dir)?;
    }

    // 重启后仍为 0，自然生长保持暂停；调回 64 后推进随机刻正常成长。
    let (auth, client) = open_server(&dir, &id).await?;
    let q = client
        .submit_server_command(Mode::Tcp, OpId(10), "/gamerule randomTickSpeed")
        .await?;
    assert_eq!(q.1.message, "gamerule randomTickSpeed = 0");
    for _ in 0..80 {
        auth.tick()?;
    }
    assert_eq!(
        block_name(&client, 11, &blocks, CROP).await?.as_deref(),
        Some("base:crop_wheat_s1")
    );

    let set = client
        .submit_server_command(Mode::Tcp, OpId(12), "/gamerule randomTickSpeed 64")
        .await?;
    assert!(set.1.message.contains("randomTickSpeed set to 64"));
    let mut grew = false;
    for i in 0..1600u64 {
        auth.tick()?;
        if i % 80 == 79
            && block_name(&client, 20 + i / 80, &blocks, CROP)
                .await?
                .as_deref()
                != Some("base:crop_wheat_s1")
        {
            grew = true;
            break;
        }
    }
    assert!(
        grew,
        "wheat should grow after setting randomTickSpeed to 64"
    );
    drop(auth);
    Ok(())
}
