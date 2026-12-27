//! 放置类任务：客户端的放置走“点某个面”的使用命令，放下去也要记进任务进度。

use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, QuestSnapshot},
    identity::Identity,
    Mode,
};
use mw_session::OpId;

#[allow(dead_code)]
mod support;
use support::craft::{make_save, seed_player, stack};
use support::life::{grants, start_with};

fn counted(snap: &QuestSnapshot, id: &str) -> bool {
    let progress = serde_json::to_value(&snap.progress).unwrap();
    !progress["entries"][id].is_null()
}

#[tokio::test]
async fn placing_from_the_hand_counts_for_place_quests() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(0, Some(stack(reg, "glass", 4)));
    })?;
    let u = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;

    // 进服：第一次同步任务书时玩家数据才装进来。
    u.client.quest_sync(Mode::Tcp, 0, None).await?;

    // 点地面石头的顶面。
    let place = AuthorityCommand::Use {
        pos: [3, 0, 3],
        face: 2,
        hand: 0,
        look: 0,
        expect_chunk_rev: 0,
    };
    u.client.submit_command(Mode::Tcp, OpId(1), &place).await?;

    let (_, snap) = u.client.quest_sync(Mode::Tcp, 0, None).await?;
    assert!(counted(&snap, "base:build_glass"), "{:?}", snap.progress);
    Ok(())
}
