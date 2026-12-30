//! 联机接线回归：遗迹封门、档案柜、指南针跨维联动、异常拒收、重连确定性与 64 位坐标隔离。

use anyhow::{anyhow, Result};
use mw_coord::{coord, Coord};
use mw_network::authority::{
    create_world, hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants,
    AuthorityService, CommandPerm, LiveClient, LOOK_NONE,
};
use mw_network::save_read::load_consistent_save;
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry, AIR, CHUNK_SIZE};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [61; 32];
const OVERWORLD: &str = "base:overworld";
const DEEP: &str = "expedition:deep";
const FAR_X: Coord = 5_000_000_000;
const FAR_Z: Coord = -4_000_000_000;

fn cpos(p: [Coord; 3]) -> ChunkPos {
    let [x, y, z] = p.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    ChunkPos::new(x, y, z)
}
fn lpos(p: [Coord; 3]) -> LocalPos {
    let [x, y, z] = p.map(|v| v.rem_euclid(coord(CHUNK_SIZE)) as u8);
    LocalPos::new(x, y, z)
}

fn setup_world(dir: &Path, seed: i64, deep: bool) -> Result<([Coord; 3], Registry, String)> {
    let tmp = tempfile::tempdir()?;
    let sp = create_world(tmp.path(), seed)?.map(|v| v as Coord);
    let mut s = DirStore::open(tmp.path(), &Registry::new())?;
    s.put(cpos(sp), &Chunk::default());
    s.flush()?;
    let mut meta = s.meta().clone();
    drop(s);
    let reg =
        load_consistent_save(tmp.path(), &BTreeSet::from([cpos(sp)]), &Default::default())?.blocks;
    if deep {
        let ds = format!("{} {} {}", sp[0], sp[1], sp[2]);
        let kvs = [
            ("dimensions", DEEP),
            ("dim.expedition-deep.generator.version", "1"),
            ("dim.expedition-deep.generator.preset", "standard"),
            ("dim.expedition-deep.spawn", ds.as_str()),
        ];
        kvs.into_iter()
            .for_each(|(k, v)| drop(meta.records.insert(k.into(), v.into())));
    }
    let mut store = DirStore::create_generational(dir, &reg, meta)?;
    store.begin_batch();
    store.put(cpos(sp), &Chunk::default());
    if deep {
        let mut floor = Chunk::default();
        floor.set(
            LocalPos::new(0, 0, 0),
            reg.lookup("base:stone").ok_or_else(|| anyhow!("stone"))?,
        );
        store.in_dimension("expedition-deep", |d| d.put(cpos(sp), &floor));
    }
    store.flush()?;
    let air = reg
        .def(AIR)
        .map_or_else(|| "base:air".into(), |d| d.name.clone());
    Ok((sp, reg, air))
}
fn put_blocks(
    dir: &Path,
    reg: &Registry,
    cp: ChunkPos,
    entries: &[([Coord; 3], &str)],
) -> Result<()> {
    let mut chunk = Chunk::default();
    for (p, n) in entries {
        chunk.set(lpos(*p), reg.lookup(n).ok_or_else(|| anyhow!("{n}"))?);
    }
    let mut store = DirStore::open(dir, reg)?;
    store.begin_batch();
    store.put(cp, &chunk);
    store.flush()?;
    Ok(())
}

fn block_at(dir: &Path, reg: &Registry, p: [Coord; 3]) -> Result<String> {
    let ch = DirStore::open_readonly(dir, reg)?
        .read_checked(cpos(p))?
        .ok_or_else(|| anyhow!("no chunk"))?;
    Ok(reg
        .def(ch.get(lpos(p)))
        .map(|d| d.name.clone())
        .unwrap_or_default())
}

struct Up {
    auth: Arc<AuthorityService>,
    c: LiveClient,
    h: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity, cp: ChunkPos, perms: &[CommandPerm]) -> Result<Up> {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&TICKET), PlayerId(7), 1, cp)?;
    g.grant_commands(PlayerId(7), perms.iter().copied());
    let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, g))?;
    let srv = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(srv.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let h = tokio::spawn(async move {
        let _ = srv.run().await;
    });
    Ok(Up { auth, c, h })
}

async fn stop(up: Up) {
    up.h.abort();
    let _ = up.h.await;
}

async fn cmd(c: &LiveClient, op: u64, t: &str) -> Result<()> {
    c.submit_server_command(Mode::Tcp, OpId(op), t).await?;
    Ok(())
}
async fn slot(c: &LiveClient, op: u64, s: u16) -> Result<()> {
    let inv = AuthorityCommand::Inv {
        kind: 3,
        slot: s,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op), &inv).await?;
    Ok(())
}
async fn use_at(c: &LiveClient, op: u64, pos: [Coord; 3], rev: u64) -> Result<()> {
    let u = AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: rev,
    };
    c.submit_command(Mode::Tcp, OpId(op), &u).await?;
    Ok(())
}
async fn chat(c: &LiveClient) -> Result<Vec<String>> {
    Ok(c.fetch_chat(Mode::Tcp, 0, 128)
        .await?
        .1
        .messages
        .into_iter()
        .map(|m| m.text)
        .collect())
}
async fn heard(c: &LiveClient, needle: &str) -> Result<bool> {
    Ok(chat(c).await?.iter().any(|l| l.contains(needle)))
}
async fn compass_n(c: &LiveClient) -> Result<usize> {
    Ok(chat(c)
        .await?
        .iter()
        .filter(|l| l.contains("指南针"))
        .count())
}
async fn compass_line(c: &LiveClient) -> Result<String> {
    let msgs = chat(c).await?;
    msgs.into_iter()
        .rev()
        .find(|l| l.contains("指南针"))
        .ok_or_else(|| anyhow!("no compass"))
}
async fn dim_of(c: &LiveClient) -> Result<String> {
    Ok(c.fetch_spawn(Mode::Tcp).await?.scope.dim.as_str().into())
}

#[tokio::test]
async fn live_ruin_door_and_compass_across_dimension_and_reconnect() -> Result<()> {
    let home = tempfile::tempdir()?;
    let (dir, id) = (
        home.path().join("save"),
        Identity::load_or_create(&home.path().join("id"))?,
    );
    let (sp, reg, air) = setup_world(&dir, 17, true)?;
    let (p1, p3) = ([sp[0] + 1, sp[1] + 1, sp[2]], [sp[0] + 2, sp[1] + 1, sp[2]]);
    let pa = [sp[0], sp[1] + 1, sp[2] + 1];
    put_blocks(
        &dir,
        &reg,
        cpos(sp),
        &[
            (p1, "base:ruin_door_t1"),
            (p3, "base:ruin_door_t3"),
            (pa, "base:ruin_sealed_archive"),
        ],
    )?;
    let perms = [CommandPerm::Give, CommandPerm::Dim];
    let up = start(&dir, &id, cpos(sp), &perms).await?;
    cmd(&up.c, 1, "/give ruin_compass 1").await?;
    cmd(&up.c, 2, "/give cut_tool_t2 1").await?;
    cmd(&up.c, 3, "/give cut_tool_t3 1").await?;
    slot(&up.c, 4, 0).await?;
    use_at(&up.c, 5, sp, 0).await?;
    let first = compass_line(&up.c).await?;
    use_at(&up.c, 6, pa, 0).await?;
    assert!(heard(&up.c, "柜里的记录已经读不出来了").await?);
    // 2 级工具无法切开 3 级封门，3 级工具可以切开。
    slot(&up.c, 7, 1).await?;
    use_at(&up.c, 8, p3, 0).await?;
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(block_at(&dir, &reg, p3)?, "base:ruin_door_t3");
    assert!(heard(&up.c, "需要能级 3 的切割工具").await?);
    slot(&up.c, 9, 2).await?;
    use_at(&up.c, 10, p3, 0).await?;
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(block_at(&dir, &reg, p3)?, air);
    // 切到深层维度后指南针不触发主世界遗迹读数。
    cmd(&up.c, 11, &format!("/dim {DEEP}")).await?;
    assert_eq!(dim_of(&up.c).await?, DEEP);
    let n0 = compass_n(&up.c).await?;
    slot(&up.c, 12, 0).await?;
    let _ = use_at(&up.c, 13, sp, 0).await;
    assert_eq!(compass_n(&up.c).await?, n0);
    up.auth.save_at_boundary(&dir)?;
    stop(up).await;
    // 重启后仍在深层维度，封门持久，回主世界读数一致。
    let up = start(&dir, &id, cpos(sp), &perms).await?;
    assert_eq!(dim_of(&up.c).await?, DEEP);
    assert_eq!(block_at(&dir, &reg, p3)?, air);
    assert_eq!(block_at(&dir, &reg, p1)?, "base:ruin_door_t1");
    cmd(&up.c, 14, &format!("/dim {OVERWORLD}")).await?;
    assert_eq!(dim_of(&up.c).await?, OVERWORLD);
    slot(&up.c, 15, 0).await?;
    use_at(&up.c, 16, sp, 0).await?;
    assert_eq!(compass_line(&up.c).await?, first);
    stop(up).await;
    Ok(())
}

#[tokio::test]
async fn live_ruin_rejections_far_coord_isolation_and_determinism() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let (sp, reg, air) = setup_world(&dir, 31, false)?;
    let (p1, p2) = ([sp[0] + 1, sp[1] + 1, sp[2]], [sp[0] + 2, sp[1] + 1, sp[2]]);
    let p_far = [FAR_X + 1, sp[1] + 1, FAR_Z];
    assert_ne!(cpos(p1), cpos(p_far));
    put_blocks(
        &dir,
        &reg,
        cpos(sp),
        &[(p1, "base:ruin_door_t1"), (p2, "base:ruin_door_t2")],
    )?;
    put_blocks(&dir, &reg, cpos(p_far), &[(p_far, "base:ruin_door_t1")])?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id, cpos(sp), &[CommandPerm::Give]).await?;
    cmd(&up.c, 1, "/give cut_tool_t2 1").await?;
    cmd(&up.c, 2, "/give ruin_compass 1").await?;
    slot(&up.c, 3, 0).await?;
    assert!(use_at(&up.c, 4, p1, 999_999).await.is_err());
    let far_reach = [sp[0] + 64, sp[1] + 1, sp[2]];
    assert!(use_at(&up.c, 5, far_reach, 0).await.is_err());
    assert!(use_at(&up.c, 6, p_far, 0).await.is_err());
    let brk = AuthorityCommand::Break {
        pos: p2,
        face: 0,
        expect_chunk_rev: 0,
    };
    assert!(up.c.submit_command(Mode::Tcp, OpId(7), &brk).await.is_err());
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(block_at(&dir, &reg, p1)?, "base:ruin_door_t1");
    assert_eq!(block_at(&dir, &reg, p2)?, "base:ruin_door_t2");
    assert_eq!(block_at(&dir, &reg, p_far)?, "base:ruin_door_t1");

    use_at(&up.c, 8, p1, 0).await?;
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(block_at(&dir, &reg, p1)?, air);
    assert_eq!(block_at(&dir, &reg, p2)?, "base:ruin_door_t2");
    assert_eq!(block_at(&dir, &reg, p_far)?, "base:ruin_door_t1");

    slot(&up.c, 9, 1).await?;
    use_at(&up.c, 10, sp, 0).await?;
    let line_a = compass_line(&up.c).await?;
    stop(up).await;
    let home_b = tempfile::tempdir()?;
    let (dir_b, id_b) = (
        home_b.path().join("save"),
        Identity::load_or_create(&home_b.path().join("id"))?,
    );
    let (sp_b, _, _) = setup_world(&dir_b, 31, false)?;
    let up_b = start(&dir_b, &id_b, cpos(sp_b), &[CommandPerm::Give]).await?;
    cmd(&up_b.c, 1, "/give ruin_compass 1").await?;
    use_at(&up_b.c, 2, sp_b, 0).await?;
    assert_eq!(compass_line(&up_b.c).await?, line_a);
    stop(up_b).await;
    Ok(())
}
