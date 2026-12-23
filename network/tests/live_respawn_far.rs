//! 床离死亡处很远时的重生：同一维度里超出视距，或床在另一个维度，都要回到床边。
//! 期望值按规则手推：床顶中心 (x+0.5, y+1, z+0.5)。

use anyhow::{anyhow, Context, Result};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient, PlayerMove,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::seed_vitals;

const TICKET: [u8; 32] = [61; 32];
/// 床不在出生区块：那一块的授权与位置无关。
const BED: [mw_coord::Coord; 3] = [25, 1, 2];
const BED_TOP: [f64; 3] = [25.5, 2.0, 2.5];
/// 从床边往外连着铺地的区块数，远端超出视距。
const STRIP: i64 = 7;

/// 主维度连着铺一条石头地，第二个区块里有一张床；另有一个带落脚石的深层维度。
fn make_save(dir: &Path) -> Result<Registry> {
    // 带生成器的维度要认得全套地形方块。
    let mut blocks = Registry::new();
    mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
    mw_sandbox::bed::register_bed_block(&mut blocks).map_err(|e| anyhow!(e))?;
    let records = [
        ("items.names", "base:bed"),
        ("dimensions", "expedition:deep"),
        ("dim.expedition-deep.generator.version", "1"),
        ("dim.expedition-deep.generator.preset", "standard"),
        ("dim.expedition-deep.spawn", "5 0 5"),
    ];
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: records.map(|(k, v)| (k.into(), v.into())).into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let stone = blocks
        .lookup("base:stone")
        .ok_or_else(|| anyhow!("stone"))?;
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    let mut home = floor.clone();
    let bed = blocks
        .lookup(mw_sandbox::bed::BED_BLOCK)
        .ok_or_else(|| anyhow!("bed"))?;
    home.set(LocalPos::new(9, 1, 2), bed);
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &floor);
    store.put(ChunkPos::new(1, 0, 0), &home);
    for x in 2..STRIP {
        store.put(ChunkPos::new(x, 0, 0), &floor);
    }
    store.in_dimension("expedition-deep", |s| s.put(ChunkPos::new(0, 0, 0), &floor));
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    drop(store);
    seed_vitals(dir, &blocks, 20)?;
    Ok(blocks)
}

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    use std::fmt::Write as _;
    let mut access =
        String::from("revision 1\nallow 7 give,dim,tp\nregion 7 edit -1 -1 -1 7 1 1\n");
    for b in hash_ticket(&TICKET) {
        write!(access, "{b:02x}")?;
    }
    writeln!(access, " 7 1 0 0 0")?;
    let file = dir.with_extension("access");
    std::fs::write(&file, access)?;
    let mut grants = AuthorityGrants::from_access_file(&file)?.1;
    grants.set_view_radius([1, 1]);
    grants.track_position(PlayerId(7), [0.5, 1.0, 0.5]);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        client,
        handle,
    })
}

async fn join(c: &LiveClient) -> Result<()> {
    let (_, open) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let first = PlayerMove {
        lease: open.lease,
        sequence: 1,
        pose: Some(open.pose),
    };
    c.update_presence(Mode::Tcp, first).await?;
    Ok(())
}

async fn say(c: &LiveClient, op: u64, line: &str) -> Result<()> {
    c.submit_server_command(Mode::Tcp, OpId(op), line).await?;
    Ok(())
}

/// 走进第 `x` 个区块：先取到那块地形，再让服务端把人放过去。
async fn walk(c: &LiveClient, blocks: &Registry, x: i64) -> Result<()> {
    let next = [(ChunkPos::new(x, 0, 0), None)];
    c.fetch_chunks(Mode::Tcp, &next, blocks)
        .await
        .context("chunk")?;
    say(c, 100 + x as u64, &format!("/tp {} 1 0.5", x * 16 + 8))
        .await
        .context("walk")
}

/// 绑床，离开床边死掉，再重生，回报落点。`dim` 是要换去的维度；不换维度时走出视距。
async fn die_away(dim: Option<&str>) -> Result<[f64; 3]> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let c = &u.client;
    join(c).await.context("join")?;
    walk(c, &blocks, 1).await?;
    c.submit_command(Mode::Tcp, OpId(1), &AuthorityCommand::Sleep { bed: BED })
        .await
        .context("sleep")?;
    match dim {
        Some(dim) => {
            say(c, 150, &format!("/dim {dim}")).await.context("dim")?;
            c.fetch_spawn(Mode::Tcp).await.context("scope")?;
            join(c).await.context("join away")?;
        }
        // 视距只有一个区块，一块一块地走远。
        None => {
            for x in 2..STRIP {
                walk(c, &blocks, x).await?;
            }
        }
    }
    say(c, 200, "/kill").await.context("kill")?;
    c.submit_command(Mode::Tcp, OpId(4), &AuthorityCommand::Respawn)
        .await
        .context("respawn")?;
    let feet = c.fetch_spawn(Mode::Tcp).await.context("landing")?.feet;
    u.handle.abort();
    Ok(feet)
}

#[tokio::test]
async fn a_bed_far_out_of_view_still_brings_the_player_home() -> Result<()> {
    assert_eq!(die_away(None).await?, BED_TOP);
    Ok(())
}

#[tokio::test]
async fn a_bed_in_another_dimension_still_brings_the_player_home() -> Result<()> {
    assert_eq!(die_away(Some("expedition:deep")).await?, BED_TOP);
    Ok(())
}
