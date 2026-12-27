//! 任务书服务端接线：合成推进任务，领奖发给本人，崩溃重启后不能重领。

use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, QuestCommand, QuestSnapshot},
    identity::Identity,
    Mode,
};
use mw_session::OpId;

#[allow(dead_code)]
mod support;
use support::craft::{make_save, player_on_disk, seed_player, stack};
use support::death::{crash, Up};
use support::life::{grants, start_with};

async fn up(dir: &std::path::Path, id: &Identity) -> Result<Up> {
    Ok(start_with(dir, id, grants(false)?, |_| ()).await?.0)
}

async fn ask(u: &Up, have: u64, command: Option<QuestCommand>) -> Result<QuestSnapshot> {
    Ok(u.client
        .quest_sync(Mode::Tcp, have, command.as_ref())
        .await?
        .1)
}

fn claim(quest: &str) -> Option<QuestCommand> {
    Some(QuestCommand::Claim {
        quest: quest.to_owned(),
        picks: Vec::new(),
    })
}

fn rounds(snap: &QuestSnapshot, id: &str) -> u64 {
    let progress = serde_json::to_value(&snap.progress).unwrap();
    progress["entries"][id]["rounds"].as_u64().unwrap_or(0)
}

#[tokio::test]
async fn crafting_completes_a_quest_and_the_reward_survives_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(9, Some(stack(reg, "log", 1)));
    })?;
    let u = up(&dir, &id).await?;

    let first = ask(&u, 0, None).await.expect("first");
    let book = first.book.as_ref().expect("book on first sync");
    assert!(book.quests.iter().any(|q| q.id == "base:workbench"));
    assert!(ask(&u, first.revision, None).await?.book.is_none());
    assert!(ask(&u, first.revision, claim("base:workbench"))
        .await
        .is_err());

    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let grid = |out: &str| {
        let out = items.id(out).unwrap();
        let mut all = recipes.makers(out).into_iter();
        all.find(|r| r.is_grid()).expect("recipe").id.clone()
    };
    let craft = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![(grid("plank"), 1), (grid("workbench"), 1)],
        containers: Vec::new(),
        reuse_held: true,
    };
    u.client
        .submit_command(Mode::Tcp, OpId(1), &craft)
        .await
        .expect("craft");

    let done = ask(&u, first.revision, None).await?;
    assert_eq!(rounds(&done, "base:workbench"), 1);
    ask(&u, first.revision, claim("base:workbench"))
        .await
        .expect("claim");
    assert!(ask(&u, first.revision, claim("base:workbench"))
        .await
        .is_err());

    // 还没到安全边界就崩溃：领奖记录和历练都靠交接日志找回。
    crash(u).await;
    let u = up(&dir, &id).await?;
    let again = ask(&u, first.revision, None).await?;
    assert_eq!(rounds(&again, "base:workbench"), 1);
    assert!(ask(&u, first.revision, claim("base:workbench"))
        .await
        .is_err());
    u.auth.save_at_boundary(&dir)?;
    assert!(player_on_disk(&dir, &blocks)?.progress.xp >= 5);
    u.handle.abort();
    Ok(())
}

const PAID: &str = r#"{
  "chapters": [{"id": "test:paid", "title": "工分"}],
  "quests": [{"id": "test:plank", "chapter": "test:paid", "title": "木板", "pos": [0, 0],
    "tasks": [{"type": "craft", "item": "plank"}], "rewards": [{"type": "coins", "amount": 30}]}]
}"#;

#[tokio::test]
async fn coin_rewards_land_in_the_purse_once_and_survive_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), PAID)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(9, Some(stack(reg, "log", 1)));
    })?;
    let u = up(&dir, &id).await?;
    let first = ask(&u, 0, None).await?;
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let plank = items.id("plank").unwrap();
    let recipe = recipes.makers(plank).into_iter().find(|r| r.is_grid());
    let craft = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![(recipe.expect("recipe").id.clone(), 1)],
        containers: Vec::new(),
        reuse_held: true,
    };
    u.client.submit_command(Mode::Tcp, OpId(1), &craft).await?;
    assert_eq!(coins(&u).await?, 0);
    ask(&u, first.revision, claim("test:plank")).await?;
    assert_eq!(coins(&u).await?, 30);
    assert!(ask(&u, first.revision, claim("test:plank")).await.is_err());

    crash(u).await;
    let u = up(&dir, &id).await?;
    assert_eq!(coins(&u).await?, 30);
    u.handle.abort();
    Ok(())
}

async fn coins(u: &Up) -> Result<u64> {
    let bytes = u.client.fetch_village(Mode::Tcp).await?;
    let state = mw_village::VillageState::decode(&bytes).map_err(|e| anyhow::anyhow!(e))?;
    Ok(state.coins)
}
