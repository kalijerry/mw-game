//! 双人组队任务书台架测试：进度共享、合并与分开提交、每人各自领奖入包、存盘重启后状态仍在。

use anyhow::{anyhow, Result};
use mw_items::{ItemRegistry, PlayerInv};
use mw_network::{
    authority::{
        hash_ticket, stage_saved_player, AuthorityCommand, AuthorityConfig, AuthorityGrants,
        AuthorityService, CommandPerm, LiveClient, QuestCommand, QuestSnapshot,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_player_store::{Mode as PlayMode, PlayerState};
use mw_session::{OpId, PlayerId};
use mw_world::{ChunkPos, Registry};
use std::{path::Path, sync::Arc, time::Duration};

#[allow(dead_code)]
mod support;
use support::{
    craft::{make_save, stack, SPOT},
    death::held,
};

const TICKET_A: [u8; 32] = [51; 32];
const TICKET_B: [u8; 32] = [52; 32];
const PLAYER_A: u64 = 7;
const PLAYER_B: u64 = 8;

const SUBMIT_QUEST: &str = r#"{
  "chapters": [{"id": "test:team", "title": "组队提交"}],
  "quests": [{
    "id": "test:logs", "chapter": "test:team", "title": "筹集原木", "pos": [0, 0],
    "tasks": [{"type": "submit", "item": "log", "count": 4}],
    "rewards": [{"type": "item", "item": "plank", "count": 6}]
  }]
}"#;

struct Rig {
    auth: Arc<AuthorityService>,
    a: LiveClient,
    b: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

impl Rig {
    async fn stop(self) {
        self.handle.abort();
        drop((self.a, self.b, self.auth));
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn seed_both(
    dir: &Path,
    blocks: &Registry,
    tweak_a: impl FnOnce(&ItemRegistry, &mut PlayerState),
    tweak_b: impl FnOnce(&ItemRegistry, &mut PlayerState),
) -> Result<()> {
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let blank = |player| PlayerState {
        player: PlayerId(player),
        revision: 1,
        position: SPOT,
        yaw: 0.0,
        pitch: 0.0,
        respawn: None,
        mode: PlayMode::Survival,
        inv: PlayerInv::new(),
        health: 20,
        air_ms: 10_000,
        diet: Vec::new(),
        dimension: mw_player_store::MAIN_DIMENSION.to_owned(),
        at: Vec::new(),
        progress: Default::default(),
        stats: Vec::new(),
        advancements: Vec::new(),
        journal_rev: None,
        bound_chest: Default::default(),
    };
    let (mut a, mut b) = (blank(PLAYER_A), blank(PLAYER_B));
    tweak_a(&items, &mut a);
    tweak_b(&items, &mut b);
    let mut world = mw_save::DirStore::open(dir, blocks)?;
    let base = world.generation().ok_or_else(|| anyhow!("no generation"))?;
    world.begin_batch();
    stage_saved_player(&mut world, &items, base, &[a, b])?;
    mw_save::ChunkStore::flush(&mut world)?;
    Ok(())
}

async fn start(dir: &Path, id: &Identity) -> Result<Rig> {
    let mut g = AuthorityGrants::new();
    for (ticket, player) in [(TICKET_A, PLAYER_A), (TICKET_B, PLAYER_B)] {
        let pid = PlayerId(player);
        g.grant(hash_ticket(&ticket), pid, 1, ChunkPos::new(0, 0, 0))?;
        g.grant_commands(pid, vec![CommandPerm::Claim]);
    }
    let mut cfg = AuthorityConfig::new(dir, g);
    cfg.packs = vec![mw_mod_claims::MANIFEST];
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let (addr, trust) = (server.local_addr(), Trust::Pinned(id.fingerprint()));
    let a = LiveClient::new(addr, trust.clone(), TICKET_A);
    let b = LiveClient::new(addr, trust, TICKET_B);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Rig { auth, a, b, handle })
}

async fn sync(client: &LiveClient, cmd: Option<QuestCommand>) -> Result<QuestSnapshot> {
    Ok(client.quest_sync(Mode::Tcp, 0, cmd.as_ref()).await?.1)
}

fn claim(quest: &str) -> Option<QuestCommand> {
    Some(QuestCommand::Claim {
        quest: quest.to_owned(),
        picks: Vec::new(),
    })
}

fn submit(quest: &str) -> Option<QuestCommand> {
    Some(QuestCommand::Submit {
        quest: quest.to_owned(),
    })
}

fn rounds(snap: &QuestSnapshot, id: &str) -> u64 {
    let val = serde_json::to_value(&snap.progress).unwrap();
    val["entries"][id]["rounds"].as_u64().unwrap_or(0)
}

fn claimed_round(snap: &QuestSnapshot, id: &str, player: u64) -> u64 {
    let val = serde_json::to_value(&snap.progress).unwrap();
    val["entries"][id]["claimed"][player.to_string()]
        .as_u64()
        .unwrap_or(0)
}

fn task_count(snap: &QuestSnapshot, id: &str, key: &str) -> u64 {
    let val = serde_json::to_value(&snap.progress).unwrap();
    val["entries"][id]["counts"][key].as_u64().unwrap_or(0)
}

async fn form_team(rig: &Rig) -> Result<()> {
    rig.a
        .submit_server_command(Mode::Tcp, OpId(1), "/team alpha")
        .await?;
    let invite = format!("/team invite {PLAYER_B} member");
    rig.a
        .submit_server_command(Mode::Tcp, OpId(2), &invite)
        .await?;
    Ok(())
}

#[tokio::test]
async fn two_teammates_share_completion_claim_to_inventory_and_survive_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_both(
        &dir,
        &blocks,
        |reg, a| a.inv.inv.set(9, Some(stack(reg, "log", 1))),
        |_, _| {},
    )?;

    let rig = start(&dir, &id).await?;
    form_team(&rig).await?;
    let _ = (sync(&rig.a, None).await?, sync(&rig.b, None).await?);
    assert_eq!(
        (held(&rig.a, "stick").await?, held(&rig.b, "stick").await?),
        (0, 0)
    );

    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let grid = |out: &str| {
        let out = items.id(out).unwrap();
        recipes
            .makers(out)
            .into_iter()
            .find(|r| r.is_grid())
            .expect("grid")
            .id
            .clone()
    };
    let craft = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![(grid("plank"), 1), (grid("workbench"), 1)],
        containers: Vec::new(),
        reuse_held: true,
    };
    rig.a.submit_command(Mode::Tcp, OpId(3), &craft).await?;

    let (a_done, b_done) = (sync(&rig.a, None).await?, sync(&rig.b, None).await?);
    assert_eq!(rounds(&a_done, "base:workbench"), 1);
    assert_eq!(rounds(&b_done, "base:workbench"), 1);

    let a_claimed = sync(&rig.a, claim("base:workbench")).await?;
    assert_eq!(claimed_round(&a_claimed, "base:workbench", PLAYER_A), 1);
    assert_eq!(claimed_round(&a_claimed, "base:workbench", PLAYER_B), 0);
    assert_eq!(
        (held(&rig.a, "stick").await?, held(&rig.b, "stick").await?),
        (8, 0)
    );
    assert!(sync(&rig.a, claim("base:workbench")).await.is_err());

    let b_claimed = sync(&rig.b, claim("base:workbench")).await?;
    assert_eq!(claimed_round(&b_claimed, "base:workbench", PLAYER_A), 1);
    assert_eq!(claimed_round(&b_claimed, "base:workbench", PLAYER_B), 1);
    assert_eq!(held(&rig.b, "stick").await?, 8);
    assert!(sync(&rig.b, claim("base:workbench")).await.is_err());

    rig.auth.save_at_boundary(&dir)?;
    rig.stop().await;

    let rig = start(&dir, &id).await?;
    for (client, player) in [(&rig.a, PLAYER_A), (&rig.b, PLAYER_B)] {
        let snap = sync(client, None).await?;
        assert_eq!(rounds(&snap, "base:workbench"), 1);
        assert_eq!(claimed_round(&snap, "base:workbench", PLAYER_A), 1);
        assert_eq!(claimed_round(&snap, "base:workbench", PLAYER_B), 1);
        assert_eq!(held(client, "stick").await?, 8, "player {player} sticks");
        assert!(sync(client, claim("base:workbench")).await.is_err());
    }
    rig.stop().await;
    Ok(())
}

#[tokio::test]
async fn two_teammates_merge_solo_submit_finish_together_and_survive_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), SUBMIT_QUEST)?;
    seed_both(
        &dir,
        &blocks,
        |reg, a| a.inv.inv.set(0, Some(stack(reg, "log", 2))),
        |reg, b| b.inv.inv.set(0, Some(stack(reg, "log", 2))),
    )?;

    let rig = start(&dir, &id).await?;
    let solo = sync(&rig.a, submit("test:logs")).await?;
    assert_eq!(task_count(&solo, "test:logs", "submit log"), 2);
    assert_eq!(rounds(&solo, "test:logs"), 0);
    assert_eq!(held(&rig.a, "log").await?, 0);

    // 建队后，甲原先独自交过的 2 根原木并进队伍，乙接着交齐剩余 2 根。
    form_team(&rig).await?;
    assert_eq!(
        task_count(&sync(&rig.b, None).await?, "test:logs", "submit log"),
        0
    );
    let _ = sync(&rig.a, None).await?;
    assert_eq!(
        task_count(&sync(&rig.b, None).await?, "test:logs", "submit log"),
        2
    );

    let finished = sync(&rig.b, submit("test:logs")).await?;
    assert_eq!(rounds(&finished, "test:logs"), 1);
    assert_eq!(held(&rig.b, "log").await?, 0);

    sync(&rig.a, claim("test:logs")).await?;
    sync(&rig.b, claim("test:logs")).await?;
    assert_eq!(
        (held(&rig.a, "plank").await?, held(&rig.b, "plank").await?),
        (6, 6)
    );

    rig.auth.save_at_boundary(&dir)?;
    rig.stop().await;

    let rig = start(&dir, &id).await?;
    for client in [&rig.a, &rig.b] {
        let snap = sync(client, None).await?;
        assert_eq!(rounds(&snap, "test:logs"), 1);
        assert_eq!(claimed_round(&snap, "test:logs", PLAYER_A), 1);
        assert_eq!(claimed_round(&snap, "test:logs", PLAYER_B), 1);
        assert_eq!(held(client, "plank").await?, 6);
        assert!(sync(client, claim("test:logs")).await.is_err());
    }
    rig.stop().await;
    Ok(())
}
