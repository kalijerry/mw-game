//! 任务书双人队伍台架与经济任务迁入验证：默认层随经济包加载，双人共享进度、各领一份、重启不丢。

use anyhow::{anyhow, Result};
use mw_items::ItemRegistry;
use mw_network::{
    authority::{
        hash_ticket, stage_saved_player, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient, QuestCommand, QuestSnapshot,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_packs::quests::{Reward, Task};
use mw_player_store::{Mode as PlayMode, PlayerState};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{ChunkPos, Registry};
use std::{path::Path, sync::Arc, time::Duration};

#[allow(dead_code)]
mod support;
use support::craft::{make_save, stack, SPOT};
use support::death::held;

const P1: PlayerId = PlayerId(7);
const P2: PlayerId = PlayerId(8);
const T1: [u8; 32] = [71; 32];
const T2: [u8; 32] = [72; 32];
const COOP: &str = r#"{
  "chapters": [{"id": "test:coop", "title": "协作"}],
  "quests": [{"id": "test:coop_plank", "chapter": "test:coop", "title": "凑木板", "pos": [0, 0],
    "tasks": [{"type": "submit", "item": "plank", "count": 4}],
    "rewards": [{"type": "coins", "amount": 5}]}]
}"#;

struct Rig {
    auth: Arc<AuthorityService>,
    a: LiveClient,
    b: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

fn packs(with_economy: bool) -> Vec<mw_runtime::PackManifest> {
    let mut all = mw_packs::builtin().manifests();
    all.retain(|m| m.id == "claims" || (with_economy && m.id == "economy"));
    all
}

fn two_grants() -> Result<AuthorityGrants> {
    let mut g = AuthorityGrants::new();
    let chunk = ChunkPos::new(0, 0, 0);
    g.grant(hash_ticket(&T1), P1, 1, chunk)?;
    g.grant(hash_ticket(&T2), P2, 1, chunk)?;
    Ok(g)
}

fn seed_two(
    dir: &Path,
    blocks: &Registry,
    tweak_a: impl FnOnce(&ItemRegistry, &mut PlayerState),
    tweak_b: impl FnOnce(&ItemRegistry, &mut PlayerState),
) -> Result<()> {
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let blank = |player: PlayerId| PlayerState {
        player,
        revision: 1,
        position: SPOT,
        yaw: 0.0,
        pitch: 0.0,
        respawn: None,
        mode: PlayMode::Survival,
        inv: mw_items::PlayerInv::new(),
        health: 20,
        air_ms: 10_000,
        diet: Vec::new(),
        dimension: mw_player_store::MAIN_DIMENSION.to_owned(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
        stats: Vec::new(),
        advancements: Vec::new(),
        journal_rev: None,
    };
    let (mut sa, mut sb) = (blank(P1), blank(P2));
    tweak_a(&items, &mut sa);
    tweak_b(&items, &mut sb);
    let mut store = DirStore::open(dir, blocks)?;
    let base = store.generation().ok_or_else(|| anyhow!("no generation"))?;
    store.begin_batch();
    stage_saved_player(&mut store, &items, base, &[sa, sb])?;
    store.flush()?;
    Ok(())
}

async fn start(dir: &Path, id: &Identity, with_economy: bool) -> Result<Rig> {
    let mut cfg = AuthorityConfig::new(dir, two_grants()?);
    cfg.packs = packs(with_economy);
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let trust = Trust::Pinned(id.fingerprint());
    let a = LiveClient::new(addr, trust.clone(), T1);
    let b = LiveClient::new(addr, trust, T2);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Rig { auth, a, b, handle })
}

async fn crash(rig: Rig) {
    rig.handle.abort();
    drop(rig.a);
    drop(rig.b);
    drop(rig.auth);
    tokio::time::sleep(Duration::from_millis(300)).await;
}

async fn sync(c: &LiveClient, have: u64, cmd: Option<QuestCommand>) -> Result<QuestSnapshot> {
    Ok(c.quest_sync(Mode::Tcp, have, cmd.as_ref()).await?.1)
}

fn claim(quest: &str, picks: Vec<usize>) -> Option<QuestCommand> {
    Some(QuestCommand::Claim {
        quest: quest.to_owned(),
        picks,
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

fn count_of(snap: &QuestSnapshot, id: &str, key: &str) -> u64 {
    let val = serde_json::to_value(&snap.progress).unwrap();
    val["entries"][id]["counts"][key].as_u64().unwrap_or(0)
}

async fn coins(c: &LiveClient) -> Result<u64> {
    let bytes = c.fetch_village(Mode::Tcp).await?;
    let state = mw_village::VillageState::decode(&bytes).map_err(|e| anyhow!(e))?;
    Ok(state.coins)
}

#[tokio::test]
async fn economy_default_quests_only_load_with_economy_pack() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let _blocks = make_save(&dir)?;

    let without = start(&dir, &id, false).await?;
    let snap = sync(&without.a, 0, None).await?;
    let book = snap.book.expect("book");
    assert!(book.quests.iter().all(|q| !q.id.starts_with("economy:")));
    without.handle.abort();
    drop(without.auth);
    tokio::time::sleep(Duration::from_millis(200)).await;

    let with = start(&dir, &id, true).await?;
    let snap = sync(&with.a, 0, None).await?;
    let book = snap.book.expect("book");
    let find = |qid: &str| book.quests.iter().find(|q| q.id == qid).unwrap();
    let torch = find("economy:torch");
    assert!(
        matches!(torch.tasks.as_slice(), [Task::Have { item, count: 1 }] if item.accepts("torch"))
    );
    assert!(matches!(torch.rewards.as_slice(), [Reward::Choice { options }] if options.len() == 3));
    let crusher = find("economy:crusher");
    assert!(
        matches!(crusher.tasks.as_slice(), [Task::Place { block, count: 1 }] if block.accepts("crusher"))
    );
    assert_eq!(crusher.rewards, [Reward::Coins { amount: 5 }]);
    let plates = find("economy:plates");
    assert!(
        matches!(plates.tasks.as_slice(), [Task::Submit { item, count: 100 }] if item.accepts("plate_steel"))
    );
    assert_eq!(plates.rewards, [Reward::Coins { amount: 5 }]);
    let assembly = find("economy:assembly");
    assert!(
        matches!(assembly.tasks.as_slice(), [Task::Place { block, count: 1 }] if block.accepts("assembly_line_controller_t3") && block.accepts("assembly_line_controller_t7"))
    );
    assert!(
        matches!(assembly.rewards.as_slice(), [Reward::Choice { options }] if options.len() == 3)
    );
    with.handle.abort();
    Ok(())
}

#[tokio::test]
async fn two_players_share_progress_claim_individually_and_survive_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), COOP)?;
    seed_two(
        &dir,
        &blocks,
        |reg, s| {
            s.inv.inv.set(9, Some(stack(reg, "torch", 1)));
            s.inv.inv.set(10, Some(stack(reg, "plank", 2)));
        },
        |reg, s| {
            s.inv.inv.set(9, Some(stack(reg, "plank", 2)));
        },
    )?;

    let rig = start(&dir, &id, true).await?;
    let first = sync(&rig.a, 0, None).await?;
    let _ = sync(&rig.b, 0, None).await?;
    rig.a
        .submit_server_command(Mode::Tcp, OpId(1), "/team workshop")
        .await?;
    rig.a
        .submit_server_command(Mode::Tcp, OpId(2), "/team invite #8 member")
        .await?;
    // claims_state 随安全边界落盘（不写交接日志）；先落一次边界固定队伍关系，再测任务领奖崩溃重放。
    rig.auth.save_at_boundary(&dir)?;

    // 显式推进模拟拍（每拍 50ms，过 1s 巡查周期）触发 economy:torch；仅玩家 7 持有火把，玩家 8 同步可见。
    let rev = first.revision;
    let mut ready = false;
    for _ in 0..30 {
        rig.auth.tick()?;
        let sb = sync(&rig.b, rev, None).await?;
        if rounds(&sb, "economy:torch") == 1 {
            ready = true;
            break;
        }
    }
    assert!(ready, "economy:torch should complete for team");
    assert_eq!(rounds(&sync(&rig.a, rev, None).await?, "economy:torch"), 1);

    // 双方各自领取三选一奖励，且不能重领。
    sync(&rig.a, rev, claim("economy:torch", vec![2])).await?;
    assert!(sync(&rig.a, rev, claim("economy:torch", vec![2]))
        .await
        .is_err());
    sync(&rig.b, rev, claim("economy:torch", vec![1])).await?;
    assert!(sync(&rig.b, rev, claim("economy:torch", vec![1]))
        .await
        .is_err());
    assert_eq!(held(&rig.a, "pouch").await?, 1);
    assert_eq!(held(&rig.b, "coal").await?, 1);

    // 协作交付：每人交 2 块木板凑满 4 块，各自领 5 工分。
    let half = sync(&rig.a, rev, submit("test:coop_plank")).await?;
    assert_eq!(count_of(&half, "test:coop_plank", "submit plank"), 2);
    assert_eq!(rounds(&half, "test:coop_plank"), 0);
    assert!(sync(&rig.a, rev, claim("test:coop_plank", vec![]))
        .await
        .is_err());
    let full = sync(&rig.b, rev, submit("test:coop_plank")).await?;
    assert_eq!(rounds(&full, "test:coop_plank"), 1);
    sync(&rig.a, rev, claim("test:coop_plank", vec![])).await?;
    sync(&rig.b, rev, claim("test:coop_plank", vec![])).await?;
    assert_eq!(coins(&rig.a).await?, 5);
    assert_eq!(coins(&rig.b).await?, 5);

    // 未落边界先崩溃重启：交接日志找回全部领奖与工分。
    crash(rig).await;
    let rig = start(&dir, &id, true).await?;
    for c in [&rig.a, &rig.b] {
        let s = sync(c, rev, None).await?;
        assert_eq!(rounds(&s, "economy:torch"), 1);
        assert_eq!(rounds(&s, "test:coop_plank"), 1);
        assert!(sync(c, rev, claim("economy:torch", vec![0])).await.is_err());
        assert!(sync(c, rev, claim("test:coop_plank", vec![]))
            .await
            .is_err());
    }
    assert_eq!(held(&rig.a, "pouch").await?, 1);
    assert_eq!(held(&rig.b, "coal").await?, 1);
    assert_eq!(coins(&rig.a).await?, 5);
    assert_eq!(coins(&rig.b).await?, 5);

    // 边界落盘后正常重启：进度、领奖标记和奖励仍在。
    rig.auth.save_at_boundary(&dir)?;
    crash(rig).await;
    let rig = start(&dir, &id, true).await?;
    for c in [&rig.a, &rig.b] {
        let s = sync(c, rev, None).await?;
        assert_eq!(rounds(&s, "economy:torch"), 1);
        assert_eq!(rounds(&s, "test:coop_plank"), 1);
        assert!(sync(c, rev, claim("economy:torch", vec![0])).await.is_err());
    }
    assert_eq!(coins(&rig.a).await?, 5);
    assert_eq!(coins(&rig.b).await?, 5);
    rig.handle.abort();
    Ok(())
}
