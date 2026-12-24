//! 打生物、用生物与固定步长回调。

use super::probe::{probe, BLOCK, GEM};
use super::{make_save, scene, start, EAST};
use anyhow::{Context, Result};
use mw_network::authority::{AuthorityCommand, LiveClient};
use mw_network::Mode;
use mw_session::OpId;
use mw_world::Registry;

async fn summon(c: &LiveClient, op: u64, at: &str) -> Result<u64> {
    let line = format!("/summon base:probe_critter {at}");
    let (_, r) = c.submit_server_command(Mode::Tcp, OpId(op), &line).await?;
    let id = r.message.strip_prefix("summoned ").context("summon")?;
    Ok(id.parse()?)
}

async fn attack(c: &LiveClient, op: u64, actor_id: u64) -> bool {
    let cmd = AuthorityCommand::Attack {
        actor_id,
        seen: None,
        at_ms: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op), &cmd).await.is_ok()
}

async fn gems(c: &LiveClient, op: u64, blocks: &Registry) -> Result<u32> {
    let (_, drops) = scene(c, op, blocks).await?;
    Ok(drops.iter().filter(|d| d.0 == GEM).map(|d| d.1).sum())
}

#[tokio::test]
async fn attack_and_use_reach_the_pack_with_cooldown_and_sight() -> Result<()> {
    let home = tempfile::tempdir()?;
    let blocks = make_save(&home.path().join("save"), &["base:stone", BLOCK])?;
    let (packs, seen) = probe();
    let (auth, c) = start(home.path(), packs).await?;
    let near = summon(&c, 1, "0.5 1 2.5").await?;
    // 挡在方块后面的和够不着的。
    let hidden = summon(&c, 2, "2.5 1 0.5").await?;
    let far = summon(&c, 3, "0.5 1 7.5").await?;

    assert!(!attack(&c, 4, hidden).await);
    assert!(!attack(&c, 5, far).await);
    assert!(seen.lock().unwrap().attacked.is_empty());

    // 拒绝时不掉东西，也不进冷却。
    seen.lock().unwrap().reject = true;
    assert!(!attack(&c, 6, near).await);
    assert_eq!(gems(&c, 100, &blocks).await?, 0);
    seen.lock().unwrap().reject = false;

    assert!(attack(&c, 7, near).await);
    assert!(!attack(&c, 8, near).await);
    assert_eq!(seen.lock().unwrap().attacked, [near, near]);
    assert_eq!(gems(&c, 101, &blocks).await?, 1);
    // 过 0.45 秒游戏时间再打。
    for _ in 0..10 {
        auth.tick()?;
    }
    assert!(attack(&c, 9, near).await);
    assert_eq!(seen.lock().unwrap().attacked, [near, near, near]);

    let used = AuthorityCommand::TendAnimal { actor_id: near };
    c.submit_command(Mode::Tcp, OpId(10), &used).await?;
    assert_eq!(seen.lock().unwrap().handled, [near]);
    Ok(())
}

#[tokio::test]
async fn step_moves_actors_across_chunks_and_errors_drop_everything() -> Result<()> {
    let home = tempfile::tempdir()?;
    let blocks = make_save(&home.path().join("save"), &["base:stone", BLOCK])?;
    let (packs, seen) = probe();
    let (auth, c) = start(home.path(), packs).await?;
    c.prepare_chunk(Mode::Tcp, EAST).await?;
    let id = summon(&c, 1, "2.5 1 2.5").await?;
    auth.tick()?;
    assert_eq!(seen.lock().unwrap().steps, 1);
    assert!(seen.lock().unwrap().east.is_empty());

    {
        let mut s = seen.lock().unwrap();
        (s.fail_step, s.shift) = (true, Some(id));
    }
    auth.tick()?;
    auth.tick()?;
    assert_eq!(gems(&c, 100, &blocks).await?, 0);
    assert_eq!(seen.lock().unwrap().steps, 3);

    seen.lock().unwrap().fail_step = false;
    auth.tick()?;
    // 下一步按新区块查得到它。
    auth.tick()?;
    let s = seen.lock().unwrap();
    assert_eq!((s.shift, s.east.as_slice()), (None, [id].as_slice()));
    Ok(())
}
