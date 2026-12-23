//! 联机的坐骑：给野生奶畜上鞍扣掉鞍，骑着跟乘坐者上一格台阶，下来后取下鞍，牲畜还在。
#![cfg(feature = "husbandry")]

use anyhow::{anyhow, Context, Result};
use mw_items::{Catalog, ItemRegistry};
use mw_network::{
    authority::{AuthorityCommand, LiveClient, PlayerMove, PlayerPose, WildActor, WildlifeClient},
    identity::Identity,
    Mode,
};
use mw_runtime::{
    actors_save::encode_actor_names, ActorBook, ActorPose, ActorSpec, NameTable, PackPlan,
    Residency, Writer,
};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_session::OpId;
use mw_transport::{MOUNT_HOST_KIND, MOUNT_KIND, MOUNT_SEAT_UP};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::{grants, start_with};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };

/// 石头平地，x ≥ 7 起高一格；(3, 1, 2.5) 处站着一只奶畜。返回它的编号。
fn make_save(dir: &Path) -> Result<u64> {
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow!(e))?;
    let stone = blocks.lookup("base:stone").context("stone")?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..16u8 {
        for z in 0..16u8 {
            chunk.set(LocalPos::new(x, 0, z), stone);
            if x >= 7 {
                chunk.set(LocalPos::new(x, 1, z), stone);
            }
        }
    }
    store.begin_batch();
    store.put(HOME, &chunk);
    let names = NameTable::from_names(vec![MOUNT_HOST_KIND.to_owned()]);
    let names = names.map_err(|e| anyhow!("{e:?}"))?;
    let spec = ActorSpec {
        half_width_mm: 450,
        height_mm: 1_100,
        speed_mm_s: 0,
        residency: Residency::Persistent,
    };
    let pose = ActorPose {
        pos_mm: [3_000, 1_000, 2_500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let mut book = ActorBook::new();
    let kind = names.handle(MOUNT_HOST_KIND).context("kind")?;
    let id = book.spawn(kind, spec, pose, 0);
    book.set_next_turn_ms(id, u64::MAX);
    let mut w = Writer::new();
    book.encode(&mut w);
    store.write_state("actors", &w.finish())?;
    store.write_state("actor_names", &encode_actor_names(&names))?;
    store.flush()?;
    Ok(id)
}

fn items() -> Result<ItemRegistry> {
    let packs = mw_packs::builtin();
    let plan = PackPlan {
        ordered: packs.manifests(),
    };
    let base = || {
        let mut catalog = Catalog::default();
        mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
        let done = packs.append_items(&plan, &mut catalog);
        done.map_err(|e| anyhow!("{e:?}"))?;
        anyhow::Ok(catalog)
    };
    let known = base()?.build().map_err(|e| anyhow!("{e:?}"))?.0;
    let mut catalog = base()?;
    let late = packs.append_late_items(&plan, &mut catalog, &known);
    late.map_err(|e| anyhow!("{e:?}"))?;
    Ok(catalog.build().map_err(|e| anyhow!("{e:?}"))?.0)
}

async fn saddles(c: &LiveClient) -> Result<u32> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = items()?;
    let id = items.id("saddle").context("saddle")?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let mine = inv.inv.slots().iter().flatten().filter(|s| s.item == id);
    Ok(mine.map(|s| s.count).sum())
}

async fn actors(c: &LiveClient, mirror: &mut WildlifeClient) -> Result<Vec<WildActor>> {
    c.fetch_wildlife(Mode::Tcp, mirror, &[HOME]).await?;
    Ok(mirror.view().context("no view")?.actors)
}

fn vehicle(op: u8, id: u64) -> AuthorityCommand {
    AuthorityCommand::Boat {
        op,
        id,
        pos_mm: [0; 3],
    }
}

#[tokio::test]
async fn a_dairy_animal_is_saddled_ridden_up_a_step_and_unsaddled() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let animal = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let packs = |cfg: &mut mw_network::authority::AuthorityConfig| {
        cfg.packs = mw_packs::builtin().manifests();
    };
    let u: Up = start_with(&dir, &id, grants(false)?, packs).await?.0;
    let c = &u.client;
    let send = |op: u64, cmd: AuthorityCommand| async move {
        c.submit_command(Mode::Tcp, OpId(op), &cmd)
            .await
            .with_context(|| format!("op {op}"))
    };
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let mut sequence = 0;
    let mut walk = |feet: [f64; 3]| {
        sequence += 1;
        PlayerMove {
            lease: here.lease,
            sequence,
            pose: Some(PlayerPose { feet, ..here.pose }),
        }
    };
    // 第一条位姿要落在出生点边上，才算入场。
    c.update_presence(Mode::Tcp, walk([0.5, 1.0, 0.6])).await?;
    for _ in 0..10 {
        u.auth.tick()?;
    }
    c.update_presence(Mode::Tcp, walk([1.5, 1.0, 2.5])).await?;
    c.submit_server_command(Mode::Tcp, OpId(2), "/give saddle")
        .await?;
    assert_eq!(saddles(c).await?, 1);

    let mut mirror = WildlifeClient::default();
    send(3, vehicle(5, animal)).await?;
    assert_eq!(saddles(c).await?, 0, "鞍装到牲畜身上了");
    let all = actors(c, &mut mirror).await?;
    assert!(all.iter().all(|a| a.id != animal), "{all:?}");
    let ride = all.iter().find(|a| a.kind == MOUNT_KIND);
    let ride = ride.context("没变成坐骑")?.id;

    send(4, vehicle(1, ride)).await?;
    let up = 1.0 + f64::from(MOUNT_SEAT_UP);
    let mut path: Vec<[f64; 3]> = (0..=6)
        .map(|i| [3.0 + 0.5 * f64::from(i), up, 2.5])
        .collect();
    path.extend((0..=6).map(|i| [6.4 + 0.5 * f64::from(i), up + 1.0, 2.5]));
    for feet in path {
        for _ in 0..10 {
            u.auth.tick()?;
        }
        let (_, at) = c.update_presence(Mode::Tcp, walk(feet)).await?;
        let near = (0..3).all(|k| (at.pose.feet[k] - feet[k]).abs() < 1e-3);
        assert!(near, "被拉回：{:?}", at.pose.feet);
    }
    let pos = |all: &[WildActor]| all.iter().find(|a| a.id == ride).map(|a| a.pos_mm);
    let top = pos(&actors(c, &mut mirror).await?).context("坐骑没了")?;
    let near = |a: [i64; 3], b: [i64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() <= 1);
    assert!(near(top.map(i64::from), [9_400, 2_000, 2_500]), "{top:?}");

    send(5, vehicle(2, ride)).await?;
    for _ in 0..10 {
        u.auth.tick()?;
    }
    // 下鞍挪到旁边，坐骑不跟过去。
    c.update_presence(Mode::Tcp, walk([9.4, 2.0, 3.9])).await?;
    assert_eq!(pos(&actors(c, &mut mirror).await?), Some(top));

    send(6, vehicle(3, ride)).await?;
    let all = actors(c, &mut mirror).await?;
    assert!(all.iter().all(|a| a.id != ride), "{all:?}");
    assert!(all.iter().any(|a| a.kind == MOUNT_HOST_KIND), "{all:?}");
    assert_eq!(saddles(c).await?, 1);
    u.handle.abort();
    Ok(())
}
