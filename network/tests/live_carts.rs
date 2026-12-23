//! 联机的矿车：坐着时跟着乘坐者的位姿走，冲出轨道也跟得上；空车由服务端按同一套规则推进。

use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_network::{
    authority::{
        AuthorityCommand, CommandPerm, LiveClient, PlayerMove, PlayerPose, WildlifeClient,
    },
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::{grants, start_with, P};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };

/// 石头平地上两段朝东的轨道，都在 x = 8 到头：z = 1 是普通铁轨，z = 4 是加速铁轨。
fn make_save(dir: &Path) -> Result<()> {
    make_save_with(dir, &[])
}

fn make_save_with(dir: &Path, extra: &[(LocalPos, &str)]) -> Result<()> {
    let mut blocks = Registry::new();
    for n in ["base:stone", "base:rail", "base:rail_booster"] {
        let mut def = BlockDef::solid(n, 1);
        def.solid = n == "base:stone";
        blocks.register(def).map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let id = |n: &str| blocks.lookup(n).unwrap();
    for x in 0..16u8 {
        for z in 0..16u8 {
            chunk.set(LocalPos::new(x, 0, z), id("base:stone"));
        }
    }
    for x in 1..8u8 {
        chunk.set(LocalPos::new(x, 1, 1), id("base:rail"));
    }
    for x in 4..8u8 {
        chunk.set(LocalPos::new(x, 1, 4), id("base:rail_booster"));
    }
    for &(at, name) in extra {
        chunk.set(at, id(name));
    }
    store.begin_batch();
    store.put(HOME, &chunk);
    store.flush()?;
    Ok(())
}

/// 第一条通过校验的位姿之后才算入场。
async fn enter(c: &LiveClient) -> Result<()> {
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let pose = PlayerPose {
        feet: [0.5, 1.0, 0.6],
        ..here.pose
    };
    let start = PlayerMove {
        lease: here.lease,
        sequence: 1,
        pose: Some(pose),
    };
    c.update_presence(Mode::Tcp, start).await?;
    Ok(())
}

fn boat(op: u8, id: u64, pos_mm: [Coord; 3]) -> AuthorityCommand {
    AuthorityCommand::Boat { op, id, pos_mm }
}

#[tokio::test]
async fn a_cart_stays_on_the_track_while_following_its_rider() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;
    let c = &u.client;
    let send = |op: u64, cmd: AuthorityCommand| async move {
        c.submit_command(Mode::Tcp, OpId(op), &cmd).await
    };
    let mut mirror = WildlifeClient::default();
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let start = PlayerMove {
        lease: here.lease,
        sequence: 1,
        pose: Some(PlayerPose {
            feet: [0.5, 1.0, 0.6],
            ..here.pose
        }),
    };
    c.update_presence(Mode::Tcp, start).await?;
    c.submit_server_command(Mode::Tcp, OpId(2), "/give cart")
        .await?;
    // 没有铁轨的地方放不下。
    assert!(send(3, boat(4, 0, [2500, 1125, 500])).await.is_err());
    send(4, boat(4, 0, [2500, 1125, 1500])).await?;
    c.fetch_wildlife(Mode::Tcp, &mut mirror, &[HOME]).await?;
    let cart = |m: &WildlifeClient| {
        m.view()
            .and_then(|v| v.actors.into_iter().find(|a| a.kind == "base:cart"))
    };
    let ship = cart(&mirror).ok_or_else(|| anyhow!("no cart"))?.id;
    send(5, boat(1, ship, [0; 3])).await?;
    let route = [
        ([2.5, 1.225, 1.5], [2500, 1125, 1500]),
        ([4.5, 1.225, 1.5], [4500, 1125, 1500]),
        // 下车挪到旁边那一步不带动矿车。
        ([4.5, 1.225, 0.5], [4500, 1125, 1500]),
        ([7.5, 1.225, 1.5], [7500, 1125, 1500]),
        // 冲出尽头（x = 8）以后一小步一小步地飞，车跟着人。
        ([8.2, 1.2, 1.5], [8200, 1100, 1500]),
        ([8.9, 1.1, 1.5], [8900, 1000, 1500]),
    ];
    for (sequence, (feet, expect)) in (2..).zip(route) {
        for _ in 0..10 {
            u.auth.tick()?;
        }
        let step = PlayerMove {
            lease: here.lease,
            sequence,
            pose: Some(PlayerPose { feet, ..here.pose }),
        };
        c.update_presence(Mode::Tcp, step).await?;
        c.fetch_wildlife(Mode::Tcp, &mut mirror, &[HOME]).await?;
        let at = cart(&mirror).ok_or_else(|| anyhow!("no cart"))?.pos_mm;
        let near = (0..3).all(|k| (at[k] - expect[k]).abs() <= 1);
        assert!(near, "{at:?}，应为 {expect:?}");
    }
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn an_empty_cart_is_launched_off_a_booster_track() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;
    let c = &u.client;
    let mut mirror = WildlifeClient::default();
    enter(c).await?;
    c.submit_server_command(Mode::Tcp, OpId(2), "/give cart")
        .await?;
    let place = boat(4, 0, [4_500, 1_125, 4_500]);
    c.submit_command(Mode::Tcp, OpId(3), &place).await?;
    let mut path = Vec::new();
    for _ in 0..80 {
        u.auth.tick()?;
        c.fetch_wildlife(Mode::Tcp, &mut mirror, &[HOME]).await?;
        let view = mirror.view().ok_or_else(|| anyhow!("no view"))?;
        let cart = view.actors.into_iter().find(|a| a.kind == "base:cart");
        path.push(cart.ok_or_else(|| anyhow!("no cart"))?.pos_mm);
    }
    let end = path[path.len() - 1];
    assert!(path.iter().any(|p| (5_000..8_000).contains(&p[0])));
    // 加速 3.5 格：v² = 2·(12 − 0.3)·3.5 = 82，卡口吃掉 16，出去时 8.1 格/秒。
    // 落 0.125 格飞 0.9 格，再以 μg = √(0.75·0.4)·20 = 11 格/秒² 滑 3 格，停在 8 + 3.9。
    assert!((end[0] - 11_900).abs() <= 250, "{end:?}");
    assert_eq!([end[1], end[2]], [1_000, 4_500]);
    u.handle.abort();
    Ok(())
}

async fn cart_height(c: &LiveClient, mirror: &mut WildlifeClient) -> Result<Coord> {
    c.fetch_wildlife(Mode::Tcp, mirror, &[HOME]).await?;
    let view = mirror.view().ok_or_else(|| anyhow!("no view"))?;
    let cart = view.actors.into_iter().find(|a| a.kind == "base:cart");
    Ok(cart.ok_or_else(|| anyhow!("no cart"))?.pos_mm[1])
}

#[tokio::test]
async fn a_cart_without_its_rail_falls_to_the_ground() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    // 三格高处一段单独的铁轨，垫着一块石头。
    let extra = [
        (LocalPos::new(2, 3, 3), "base:stone"),
        (LocalPos::new(2, 4, 3), "base:rail"),
    ];
    make_save_with(&dir, &extra)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut access = grants(false)?;
    access.grant_commands(PlayerId(P), vec![CommandPerm::Give, CommandPerm::SetBlock]);
    let u: Up = start_with(&dir, &id, access, |_| ()).await?.0;
    let c = &u.client;
    let mut mirror = WildlifeClient::default();
    enter(c).await?;
    c.submit_server_command(Mode::Tcp, OpId(2), "/give cart")
        .await?;
    let place = boat(4, 0, [2_500, 4_125, 3_500]);
    c.submit_command(Mode::Tcp, OpId(3), &place).await?;
    for _ in 0..20 {
        u.auth.tick()?;
    }
    assert_eq!(cart_height(c, &mut mirror).await?, 4_125, "有轨时不掉");
    c.submit_server_command(Mode::Tcp, OpId(4), "/setblock 2 4 3 base:air")
        .await?;
    c.submit_server_command(Mode::Tcp, OpId(5), "/setblock 2 3 3 base:air")
        .await?;
    for _ in 0..10 {
        u.auth.tick()?;
    }
    // 半秒自由落体约 2.5 格。
    let dropped = 4_125 - cart_height(c, &mut mirror).await?;
    assert!((2_000..=3_100).contains(&dropped), "掉了 {dropped}");
    for _ in 0..60 {
        u.auth.tick()?;
    }
    assert_eq!(cart_height(c, &mut mirror).await?, 1_000, "停在方块顶上");
    u.handle.abort();
    Ok(())
}
