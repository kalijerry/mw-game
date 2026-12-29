//! 纯底座农耕、骨粉与堆肥桶联机闭环测试：双客户端各自锄地/堆肥、重启保留作物阶段与堆肥层数。

use anyhow::{anyhow, Context, Result};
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
use std::path::Path;
use std::sync::Arc;

const TICKET_A: [u8; 32] = [61; 32];
const TICKET_B: [u8; 32] = [62; 32];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
const DIRT_A: [Coord; 3] = [1, 0, 0];
const DIRT_B: [Coord; 3] = [2, 0, 0];
const COMPOST_A: [Coord; 3] = [1, 1, 2];
const COMPOST_B: [Coord; 3] = [2, 1, 2];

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
    mw_sandbox::farming_blocks::register_farming_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 1, 0]),
        seed: 23,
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
    put(&mut chunk, COMPOST_A, mw_sandbox::farming_blocks::COMPOSTER);
    put(&mut chunk, COMPOST_B, mw_sandbox::farming_blocks::COMPOSTER);
    put(&mut chunk, [4, 0, 0], "base:grass");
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

async fn open_server(
    dir: &Path,
    id: &Identity,
) -> Result<(Arc<AuthorityService>, LiveClient, LiveClient)> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET_A), PlayerId(1), 1, HOME)?;
    grants.grant(hash_ticket(&TICKET_B), PlayerId(2), 2, HOME)?;
    grants.grant_commands(PlayerId(1), [CommandPerm::Give]);
    grants.grant_commands(PlayerId(2), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(dir, grants);
    cfg.tick_ms = 50;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let trust = Trust::Pinned(id.fingerprint());
    let a = LiveClient::new(addr, trust.clone(), TICKET_A);
    let b = LiveClient::new(addr, trust, TICKET_B);
    tokio::spawn(server.run());
    Ok((auth, a, b))
}

async fn give(c: &LiveClient, op: u64, item: &str, count: u32) -> Result<()> {
    c.submit_server_command(Mode::Tcp, OpId(op), &format!("/give {item} {count}"))
        .await?;
    Ok(())
}

async fn select(c: &LiveClient, op: u64, slot: u16) -> Result<()> {
    c.submit_command(
        Mode::Tcp,
        OpId(op),
        &AuthorityCommand::Inv {
            kind: 3,
            slot,
            slot2: 0,
            button: 0,
            expect_rev: 0,
        },
    )
    .await?;
    Ok(())
}

async fn use_at(c: &LiveClient, op: u64, pos: [Coord; 3]) -> Result<()> {
    c.submit_command(
        Mode::Tcp,
        OpId(op),
        &AuthorityCommand::Use {
            pos,
            face: 2,
            hand: 0,
            look: LOOK_NONE,
            expect_chunk_rev: 0,
        },
    )
    .await?;
    Ok(())
}

async fn count_item(c: &LiveClient, item: &str) -> Result<u32> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    Ok(inv.inv.count(items.id(item).context("item")?))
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
async fn dual_clients_till_plant_bonemeal_compost_and_survive_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("save");
    let blocks = make_world(&dir)?;
    let id = Identity::load_or_create(&tmp.path().join("id"))?;
    let crop_pos = [DIRT_A[0], DIRT_A[1] + 1, DIRT_A[2]];

    {
        let (auth, a, b) = open_server(&dir, &id).await?;
        give(&a, 1, "wooden_hoe", 1).await?;
        give(&b, 1, "wooden_hoe", 1).await?;
        select(&a, 2, 0).await?;
        select(&b, 2, 0).await?;
        use_at(&a, 3, DIRT_A).await?;
        use_at(&b, 3, DIRT_B).await?;

        assert_eq!(
            block_name(&a, 4, &blocks, DIRT_A).await?.as_deref(),
            Some("base:farmland")
        );
        assert_eq!(
            block_name(&b, 4, &blocks, DIRT_B).await?.as_deref(),
            Some("base:farmland")
        );

        give(&a, 5, "seed_wheat", 2).await?;
        select(&a, 6, 1).await?;
        use_at(&a, 7, DIRT_A).await?;
        assert_eq!(
            block_name(&a, 8, &blocks, crop_pos).await?.as_deref(),
            Some("base:crop_wheat_s1")
        );

        give(&a, 9, "bone_meal", 4).await?;
        select(&a, 10, 2).await?;
        use_at(&a, 11, crop_pos).await?;
        let grown = block_name(&a, 12, &blocks, crop_pos).await?;
        assert!(
            matches!(
                grown.as_deref(),
                Some("base:crop_wheat_s2" | "base:crop_wheat_s3" | "base:crop_wheat_s4")
            ),
            "unexpected crop after bone meal: {grown:?}"
        );

        // 双客户端各自向堆肥桶投入面包（空桶首投必升第 1 层）。
        give(&a, 13, "bread", 2).await?;
        give(&b, 5, "bread", 2).await?;
        select(&a, 14, 3).await?;
        select(&b, 6, 1).await?;
        use_at(&a, 15, COMPOST_A).await?;
        use_at(&b, 7, COMPOST_B).await?;
        assert_eq!(count_item(&a, "bread").await?, 1);
        assert_eq!(count_item(&b, "bread").await?, 1);

        auth.save_at_boundary(&dir)?;
    }

    // 重启后作物阶段保留，且堆肥桶可继续填满、推进随机刻成熟并产出骨粉。
    let (auth, a, _) = open_server(&dir, &id).await?;
    let persisted = block_name(&a, 20, &blocks, crop_pos).await?;
    assert!(
        matches!(
            persisted.as_deref(),
            Some("base:crop_wheat_s2" | "base:crop_wheat_s3" | "base:crop_wheat_s4")
        ),
        "crop stage lost after restart: {persisted:?}"
    );
    give(&a, 21, "bread", 14).await?;
    select(&a, 22, 3).await?;
    for op in 23..=35 {
        let _ = use_at(&a, op, COMPOST_A).await;
    }
    auth.tick()?;
    auth.tick()?;
    // 堆肥桶达 8 级后右键取出骨粉。
    use_at(&a, 40, COMPOST_A)
        .await
        .context("harvest composter")?;
    let meal = count_item(&a, "bone_meal").await?;
    assert!(
        meal >= 4,
        "expected >= 4 bone_meal after composter harvest, got {meal}"
    );
    drop(auth);
    Ok(())
}
