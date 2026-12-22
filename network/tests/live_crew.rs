//! 联机指挥台：真实客户端下令，看得到飞行机，方块被挖走，挖出的进工程仓，再用仓里的填回去。

use anyhow::{anyhow, Context, Result};
use mw_command::Area;
use mw_crew::{Job, DRONE_KIND};
use mw_network::{
    authority::{AuthorityCommand, CrewOrder, LiveClient, PlayerMove, PlayerPose, WildlifeClient},
    identity::Identity,
    Mode,
};
use mw_runtime::PackManifest;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::{grants, start_with};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const POST: [i32; 3] = [2, 4, 1];
const DEPOT: [i32; 3] = [4, 4, 1];

/// 四层厚的泥土地，上面有指挥台；工程仓由玩家自己放。
fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    for n in ["base:dirt", mw_command::POST_BLOCK, mw_crew::DEPOT_BLOCK] {
        blocks
            .register(BlockDef::solid(n, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 4, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let id = |name: &str| blocks.lookup(name).unwrap();
    for i in 0..16 * 16 * 4 {
        let at = LocalPos::new((i % 16) as u8, (i / 256) as u8, (i / 16 % 16) as u8);
        chunk.set(at, id("base:dirt"));
    }
    let [x, y, z] = POST.map(|v| v as u8);
    chunk.set(LocalPos::new(x, y, z), id(mw_command::POST_BLOCK));
    store.begin_batch();
    store.put(HOME, &chunk);
    store.flush()?;
    Ok(())
}

async fn drones(c: &LiveClient, mirror: &mut WildlifeClient) -> Result<usize> {
    c.fetch_wildlife(Mode::Tcp, mirror, &[HOME]).await?;
    let view = mirror.view().ok_or_else(|| anyhow!("no view"))?;
    Ok(view.actors.iter().filter(|a| a.kind == DRONE_KIND).count())
}

/// 指挥台和工程仓的物品在方块状态包里，配方要用到工业线的材料。
fn packs() -> Vec<PackManifest> {
    let wanted = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "blocks",
    ];
    let all = mw_packs::builtin().manifests().into_iter();
    all.filter(|m| wanted.contains(&m.id)).collect()
}

/// 工程仓里有没有泥土。内容字节里物品按键名写。
async fn stocked(c: &LiveClient) -> Result<bool> {
    let (_, snap) = c.fetch_container(Mode::Tcp, DEPOT).await?;
    let bytes = snap.data.context("no depot")?;
    Ok(bytes.windows(4).any(|w| w == b"dirt"))
}

fn order(job: Job) -> AuthorityCommand {
    let area = Area {
        min: [8, 8],
        max: [10, 10],
    };
    AuthorityCommand::Crew {
        post: POST,
        order: CrewOrder::Work(vec![(area, job)]),
    }
}

#[tokio::test]
async fn a_client_orders_digging_and_filling_from_the_post() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |cfg| cfg.packs = packs())
        .await?
        .0;
    let c = &u.client;
    let send = |op: u64, cmd: AuthorityCommand| async move {
        let done = c.submit_command(Mode::Tcp, OpId(op), &cmd).await;
        if done.is_err() {
            let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 32).await?;
            eprintln!(
                "第 {op} 条被拒：{:?}",
                chat.messages.last().map(|m| &m.text)
            );
        }
        done
    };
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let walk = |sequence: u64| PlayerMove {
        lease: here.lease,
        sequence,
        pose: Some(PlayerPose {
            feet: [0.5, 4.0, 0.5],
            ..here.pose
        }),
    };
    let (_, at) = c.update_presence(Mode::Tcp, walk(1)).await?;
    assert_eq!(at.pose.feet, [0.5, 4.0, 0.5], "站到了指挥台前");
    let mut mirror = WildlifeClient::default();
    assert!(send(2, order(Job::Dig(1))).await.is_err(), "还没有工程仓");
    c.submit_server_command(Mode::Tcp, OpId(3), "/give work_depot")
        .await?;
    let block = mw_crew::DEPOT_BLOCK.to_owned();
    send(4, AuthorityCommand::PlaceBlock { pos: DEPOT, block }).await?;

    send(5, order(Job::Dig(1))).await?;
    for _ in 0..20 {
        u.auth.tick()?;
    }
    assert_eq!(drones(c, &mut mirror).await?, mw_crew::DRONES);
    c.update_presence(Mode::Tcp, walk(2)).await?;
    for _ in 0..200 {
        u.auth.tick()?;
    }
    assert_eq!(drones(c, &mut mirror).await?, 0, "收工后撤下");
    assert!(stocked(c).await?, "挖出的进了工程仓");

    // 手里拿着泥土再填回去，仓里的正好用完。
    c.submit_server_command(Mode::Tcp, OpId(6), "/give dirt")
        .await?;
    c.update_presence(Mode::Tcp, walk(3)).await?;
    send(7, order(Job::Fill(1))).await?;
    for _ in 0..240 {
        u.auth.tick()?;
    }
    assert!(!stocked(c).await?);
    u.handle.abort();
    Ok(())
}
