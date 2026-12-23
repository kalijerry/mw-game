//! 联机回归：地下遗迹封门不可用镐挖开，只能手持对应能级切割工具右键切开。

use anyhow::{anyhow, Result};
use mw_coord::{coord, Coord};
use mw_network::authority::{
    create_world, hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants,
    AuthorityService, CommandPerm, LiveClient, LOOK_NONE,
};
use mw_network::save_read::{load_consistent_save, PublishOptions};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry, AIR, CHUNK_SIZE};
use std::collections::BTreeSet;
use std::path::Path;

const TICKET: [u8; 32] = [54; 32];

async fn use_block(c: &LiveClient, op: u64, pos: [Coord; 3]) -> Result<()> {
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

fn block_name_at(
    auth: &AuthorityService,
    dir: &Path,
    reg: &Registry,
    pos: [Coord; 3],
) -> Result<String> {
    auth.save_at_boundary(dir)?;
    let cpos = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk_pos = ChunkPos::new(cpos[0], cpos[1], cpos[2]);
    let local = pos.map(|v| v.rem_euclid(coord(CHUNK_SIZE)) as u8);
    let store = DirStore::open_readonly(dir, reg)?;
    let chunk = store
        .read_checked(chunk_pos)?
        .ok_or_else(|| anyhow!("missing chunk"))?;
    let id = chunk.get(LocalPos::new(local[0], local[1], local[2]));
    Ok(reg.def(id).map(|d| d.name.clone()).unwrap_or_default())
}

async fn heard(c: &LiveClient, word: &str) -> Result<bool> {
    let (_, batch) = c.fetch_chat(Mode::Tcp, 0, 64).await?;
    Ok(batch.messages.iter().any(|m| m.text.contains(word)))
}

async fn select_key(c: &LiveClient, op: u64, slot: u16) -> Result<()> {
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

#[tokio::test]
async fn live_ruin_door_rejects_pickaxe_and_requires_matching_cut_tool() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let spawn = create_world(&dir, 17)?.map(|v| v as Coord);
    let cpos = spawn.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk_pos = ChunkPos::new(cpos[0], cpos[1], cpos[2]);

    // 先把区块写入存档，以便读取完整方块名表。
    let mut store = DirStore::open(&dir, &Registry::new())?;
    store.put(chunk_pos, &Chunk::default());
    store.flush()?;
    drop(store);

    let saved = load_consistent_save(
        &dir,
        &BTreeSet::from([chunk_pos]),
        &PublishOptions::default(),
    )?;
    let reg = saved.blocks;
    let air_name = reg.def(AIR).map(|d| d.name.as_str()).unwrap_or("base:air");
    let d1 = reg.lookup("base:ruin_door_t1").expect("ruin_door_t1");
    let d2 = reg.lookup("base:ruin_door_t2").expect("ruin_door_t2");
    let p1 = [spawn[0] + 1, spawn[1] + 1, spawn[2]];
    let p2 = [spawn[0] + 2, spawn[1] + 1, spawn[2]];

    let mut chunk = Chunk::default();
    let local = |p: [Coord; 3]| {
        let l = p.map(|v| v.rem_euclid(coord(CHUNK_SIZE)) as u8);
        LocalPos::new(l[0], l[1], l[2])
    };
    chunk.set(local(p1), d1);
    chunk.set(local(p2), d2);
    let mut store = DirStore::open(&dir, &reg)?;
    store.begin_batch();
    store.put(chunk_pos, &chunk);
    store.flush()?;
    drop(store);

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, chunk_pos)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    c.submit_server_command(Mode::Tcp, OpId(1), "/give iron_pick 1")
        .await?;
    c.submit_server_command(Mode::Tcp, OpId(2), "/give cut_tool_t1 1")
        .await?;
    c.submit_server_command(Mode::Tcp, OpId(3), "/give cut_tool_t2 1")
        .await?;

    // 铁镐既挖不开，右键也打不开。
    select_key(&c, 4, 0).await?;
    let break_res = c
        .submit_command(
            Mode::Tcp,
            OpId(5),
            &AuthorityCommand::Break {
                pos: p1,
                face: 0,
                expect_chunk_rev: 0,
            },
        )
        .await;
    assert!(break_res.is_err(), "铁镐不应挖开封门");
    assert_eq!(block_name_at(&auth, &dir, &reg, p1)?, "base:ruin_door_t1");

    use_block(&c, 6, p1).await?;
    assert_eq!(block_name_at(&auth, &dir, &reg, p1)?, "base:ruin_door_t1");
    assert!(heard(&c, "需要能级 1 的切割工具").await?);

    // 1 级切割工具开不了 2 级封门，能开 1 级封门。
    select_key(&c, 7, 1).await?;
    use_block(&c, 8, p2).await?;
    assert_eq!(block_name_at(&auth, &dir, &reg, p2)?, "base:ruin_door_t2");
    assert!(heard(&c, "需要能级 2 的切割工具").await?);

    use_block(&c, 9, p1).await?;
    assert_eq!(block_name_at(&auth, &dir, &reg, p1)?, air_name);

    // 2 级切割工具能开 2 级封门。
    select_key(&c, 10, 2).await?;
    use_block(&c, 11, p2).await?;
    assert_eq!(block_name_at(&auth, &dir, &reg, p2)?, air_name);
    Ok(())
}
