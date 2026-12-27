//! 游戏内编辑任务书：只有管理员能改，改动写进世界自定义层，重启后仍在。

use anyhow::Result;
use mw_network::{
    authority::{QuestCommand, QuestSnapshot},
    identity::Identity,
    Mode,
};
use mw_session::PlayerId;

#[allow(dead_code)]
mod support;
use support::craft::make_save;
use support::death::Up;
use support::life::{grants, start_with, P};

async fn up(dir: &std::path::Path, id: &Identity, admin: bool) -> Result<Up> {
    let grants = grants(false)?;
    grants.set_admin(PlayerId(P), admin);
    Ok(start_with(dir, id, grants, |_| ()).await?.0)
}

async fn ask(u: &Up, command: Option<serde_json::Value>) -> Result<QuestSnapshot> {
    let command: Option<QuestCommand> = command.map(serde_json::from_value).transpose()?;
    Ok(u.client
        .quest_sync(Mode::Tcp, 0, command.as_ref())
        .await?
        .1)
}

fn edit(edit: serde_json::Value) -> Option<serde_json::Value> {
    Some(serde_json::json!({"do": "edit", "edit": edit}))
}

fn ids(snap: &QuestSnapshot) -> Vec<String> {
    let book = snap.book.as_ref().expect("book");
    book.quests.iter().map(|q| q.id.clone()).collect()
}

#[tokio::test]
async fn admins_edit_the_book_and_edits_survive_a_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let drop = edit(serde_json::json!({"op": "drop_defaults"}));
    let chapter = edit(serde_json::json!({
        "op": "set_chapter", "chapter": {"id": "custom:c", "title": "Mine"}
    }));
    let quest = |tasks: serde_json::Value| {
        edit(serde_json::json!({"op": "set_quest", "quest": {
            "id": "custom:q", "chapter": "custom:c", "title": "First", "tasks": tasks
        }}))
    };

    let u = up(&dir, &id, false).await?;
    let before = ask(&u, None).await?;
    assert!(!before.can_edit);
    assert!(ask(&u, drop.clone()).await.is_err());
    assert!(!dir.join("quests.json").exists());
    u.handle.abort();

    let u = up(&dir, &id, true).await?;
    assert!(ask(&u, None).await?.can_edit);
    assert!(ids(&ask(&u, drop).await?).is_empty());
    ask(&u, chapter).await?;
    assert!(ask(&u, quest(serde_json::json!([]))).await.is_err(), "no tasks");
    let after = ask(&u, quest(serde_json::json!([{"type": "check"}]))).await?;
    assert_eq!(ids(&after), ["custom:q"]);
    assert_ne!(after.revision, before.revision);
    u.handle.abort();

    let u = up(&dir, &id, true).await?;
    assert_eq!(ids(&ask(&u, None).await?), ["custom:q"]);
    u.handle.abort();
    Ok(())
}
