//! 轻量版终局任务：完成后本人收到一次通关通知，重启后不重复。

use anyhow::Result;
use mw_network::{
    authority::{create_world_with, AuthorityConfig, NewWorldSpec, QuestCommand},
    identity::Identity,
    Mode,
};
use mw_packs::Edition;
use mw_save::{ChunkStore, DirStore};
use mw_world::{Chunk, ChunkPos, Registry};

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::{grants, start_with};

/// 把终局任务换成一个勾选项，省掉整条终局生产线。
const CUSTOM: &str = r#"{"chapters":[{"id":"light:omni_road","title":"goal"}],
    "quests":[{"id":"light:omni","chapter":"light:omni_road","title":"goal",
    "tasks":[{"type":"check"}]}]}"#;

/// 按存档里的玩法包开服。
async fn up(dir: &std::path::Path, id: &Identity) -> Result<Up> {
    let tune = |cfg: &mut AuthorityConfig| {
        *cfg = AuthorityConfig::from_saved(dir, cfg.grants.clone());
    };
    Ok(start_with(dir, id, grants(false)?, tune).await?.0)
}

/// 同步几秒任务书（让玩家算在线），数收到的通关通知。
async fn notices(u: &Up, want: usize) -> Result<usize> {
    let mut seen = 0;
    for _ in 0..30 {
        u.client.quest_sync(Mode::Tcp, 0, None).await?;
        // 测试里没有开服主循环，自己走拍：任务书每秒巡查一次。
        for _ in 0..25 {
            u.auth.tick()?;
        }
        let (_, batch) = u.client.fetch_chat(Mode::Tcp, 0, 64).await?;
        seen = batch
            .messages
            .iter()
            .filter(|m| m.text.starts_with("edition_victory:"))
            .count();
        if want > 0 && seen >= want {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Ok(seen)
}

#[tokio::test]
async fn finishing_the_light_goal_is_announced_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    create_world_with(
        &dir,
        &NewWorldSpec {
            edition: Edition::Light,
            preset: "flat".to_owned(),
            ..NewWorldSpec::new(7)
        },
    )?;
    std::fs::write(dir.join("quests.json"), CUSTOM)?;
    // 授权玩家的出生区块要在盘上，新世界里还没有。
    let mut store = DirStore::open(&dir, &Registry::new())?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    drop(store);
    let u = up(&dir, &id).await?;
    assert_eq!(notices(&u, 0).await?, 0, "没完成时不通知");

    let check = QuestCommand::Check {
        quest: "light:omni".to_owned(),
    };
    u.client.quest_sync(Mode::Tcp, 0, Some(&check)).await?;
    assert_eq!(notices(&u, 1).await?, 1);
    assert_eq!(notices(&u, 2).await?, 1, "只通知一次");
    u.auth.save_at_boundary(&dir)?;
    u.handle.abort();
    drop(u);

    let u = up(&dir, &id).await?;
    assert_eq!(notices(&u, 0).await?, 0, "重开后不再通知");
    u.handle.abort();
    Ok(())
}
