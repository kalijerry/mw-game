//! 联机任务书接线验证：同步、确认/交付/全领、团队共享、幂等拒收、权限/非法参数拒收与远坐标确定性。

use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_items::{ItemRegistry, PlayerInv};
use mw_network::{
    authority::{
        hash_ticket, stage_saved_player, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, PlayerMove, QuestCommand, QuestSnapshot,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_player_store::{Mode as PlayMode, PlayerState, MAIN_DIMENSION};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{ChunkPos, Registry};
use std::{path::Path, sync::Arc};

#[allow(dead_code)]
mod support;
use support::craft::{make_save, stack, SPOT};
use support::death::held;

const P1: PlayerId = PlayerId(7);
const P2: PlayerId = PlayerId(8);
const T1: [u8; 32] = [81; 32];
const T2: [u8; 32] = [82; 32];
const T_BAD: [u8; 32] = [99; 32];

const FAR_X: Coord = 5_000_000_008;
const FAR_Z: Coord = -4_200_000_008;

const SOLO_BOOK: &str = r#"{
  "chapters": [{"id": "test:wiring", "title": "Wiring"}],
  "quests": [
    {"id": "test:check", "chapter": "test:wiring", "title": "Check", "pos": [0, 0],
      "tasks": [{"type": "check"}], "rewards": [{"type": "coins", "amount": 15}]},
    {"id": "test:choice", "chapter": "test:wiring", "title": "Choice", "pos": [1, 0],
      "tasks": [{"type": "check"}], "rewards": [{"type": "choice", "options": [
        {"item": "coal", "count": 1}, {"item": "stick", "count": 2}]}]},
    {"id": "test:submit", "chapter": "test:wiring", "title": "Submit", "pos": [2, 0],
      "tasks": [{"type": "submit", "item": "plank", "count": 2}],
      "rewards": [{"type": "coins", "amount": 10}]}
  ]
}"#;

const TEAM_BOOK: &str = r#"{
  "chapters": [{"id": "test:team_far", "title": "TeamFar"}],
  "quests": [
    {"id": "test:far_visit", "chapter": "test:team_far", "title": "FarVisit", "pos": [0, 0],
      "tasks": [{"type": "visit", "dimension": "base:overworld", "at": [5000000008, -4200000008], "radius": 4}],
      "rewards": [{"type": "coins", "amount": 20}]},
    {"id": "test:coop_submit", "chapter": "test:team_far", "title": "CoopSubmit", "pos": [1, 0],
      "tasks": [{"type": "submit", "item": "plank", "count": 2}],
      "rewards": [{"type": "coins", "amount": 10}]}
  ]
}"#;

struct Rig {
    auth: Arc<AuthorityService>,
    a: LiveClient,
    b: LiveClient,
    bad: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

fn seed_two(
    dir: &Path,
    blocks: &Registry,
    with_far_floor: bool,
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
        inv: PlayerInv::new(),
        health: 20,
        air_ms: 10_000,
        diet: Vec::new(),
        dimension: MAIN_DIMENSION.to_owned(),
        at: Vec::new(),
        progress: Default::default(),
        stats: Vec::new(),
        advancements: Vec::new(),
        journal_rev: None,
        bound_chest: Default::default(),
    };
    let (sa, mut sb) = (blank(P1), blank(P2));
    tweak_b(&items, &mut sb);
    let mut store = DirStore::open(dir, blocks)?;
    let base = store.generation().ok_or_else(|| anyhow!("no generation"))?;
    store.begin_batch();
    if with_far_floor {
        let mut floor = mw_world::Chunk::default();
        let stone = mw_world::BlockRegistry::lookup(blocks, "base:stone").expect("stone");
        for x in 0..16 {
            for z in 0..16 {
                floor.set(mw_world::LocalPos::new(x, 0, z), stone);
            }
        }
        store.put(
            ChunkPos::new(FAR_X.div_euclid(16), 0, FAR_Z.div_euclid(16)),
            &floor,
        );
    }
    stage_saved_player(&mut store, &items, base, &[sa, sb])?;
    store.flush()?;
    Ok(())
}

async fn start(dir: &Path, id: &Identity, grant_far: bool) -> Result<Rig> {
    let mut g = AuthorityGrants::new();
    for (ticket, player) in [(T1, P1), (T2, P2)] {
        g.grant(hash_ticket(&ticket), player, 1, ChunkPos::new(0, 0, 0))?;
        g.grant_commands(player, vec![CommandPerm::Claim]);
    }
    if grant_far {
        g.grant_commands(P1, vec![CommandPerm::Tp]);
        let far_chunk = ChunkPos::new(FAR_X.div_euclid(16), 0, FAR_Z.div_euclid(16));
        g.grant(hash_ticket(&T1), P1, 1, far_chunk)?;
    }
    let mut cfg = AuthorityConfig::new(dir, g);
    cfg.packs = vec![mw_mod_claims::MANIFEST];
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let (addr, trust) = (server.local_addr(), Trust::Pinned(id.fingerprint()));
    let (a, b, bad) = (
        LiveClient::new(addr, trust.clone(), T1),
        LiveClient::new(addr, trust.clone(), T2),
        LiveClient::new(addr, trust, T_BAD),
    );
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Rig {
        auth,
        a,
        b,
        bad,
        handle,
    })
}

async fn sync(client: &LiveClient, have: u64, cmd: Option<QuestCommand>) -> Result<QuestSnapshot> {
    Ok(client.quest_sync(Mode::Tcp, have, cmd.as_ref()).await?.1)
}

fn claim(q: &str, picks: Vec<usize>) -> Option<QuestCommand> {
    Some(QuestCommand::Claim {
        quest: q.into(),
        picks,
    })
}

fn check(q: &str) -> Option<QuestCommand> {
    Some(QuestCommand::Check { quest: q.into() })
}

fn submit(q: &str) -> Option<QuestCommand> {
    Some(QuestCommand::Submit { quest: q.into() })
}

fn rounds(snap: &QuestSnapshot, id: &str) -> u64 {
    let val = serde_json::to_value(&snap.progress).expect("progress json");
    val["entries"][id]["rounds"].as_u64().unwrap_or(0)
}

async fn coins(client: &LiveClient) -> Result<u64> {
    let bytes = client.fetch_village(Mode::Tcp).await?;
    let state = mw_village::VillageState::decode(&bytes).map_err(|e| anyhow!(e))?;
    Ok(state.coins)
}

#[tokio::test]
async fn sync_check_claim_all_and_permission_refusals() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), SOLO_BOOK)?;
    seed_two(&dir, &blocks, false, |_, _| {})?;
    let rig = start(&dir, &id, false).await?;
    assert!(sync(&rig.bad, 0, None).await.is_err());
    let first = sync(&rig.a, 0, None).await?;
    assert!(first.book.is_some() && !first.can_edit);
    assert!(first.advancements.is_some() && first.stats.is_some());
    let rev = first.revision;
    assert!(sync(&rig.a, rev, None).await?.book.is_none());

    let drop_defaults: QuestCommand =
        serde_json::from_value(serde_json::json!({"do": "edit", "edit": {"op": "drop_defaults"}}))?;
    assert!(sync(&rig.a, rev, Some(drop_defaults)).await.is_err());
    assert!(sync(&rig.a, rev, claim("test:check", vec![]))
        .await
        .is_err());
    assert!(sync(&rig.a, rev, claim("test:missing", vec![]))
        .await
        .is_err());
    let _ = sync(&rig.a, rev, submit("test:submit")).await?;
    assert_eq!(coins(&rig.a).await?, 0);

    let checked = sync(&rig.a, rev, check("test:check")).await?;
    assert_eq!(rounds(&checked, "test:check"), 1);
    let _ = sync(&rig.a, rev, check("test:choice")).await?;
    // ClaimAll 领取无选项任务，跳过多选一任务。
    let _ = sync(&rig.a, rev, Some(QuestCommand::ClaimAll)).await?;
    assert_eq!(coins(&rig.a).await?, 15);
    assert!(sync(&rig.a, rev, claim("test:check", vec![]))
        .await
        .is_err());
    assert_eq!(coins(&rig.a).await?, 15);
    assert!(sync(&rig.a, rev, claim("test:choice", vec![99]))
        .await
        .is_err());
    assert_eq!(held(&rig.a, "stick").await?, 0);
    let _ = sync(&rig.a, rev, claim("test:choice", vec![1])).await?;
    assert_eq!(held(&rig.a, "stick").await?, 2);
    assert!(sync(&rig.a, rev, claim("test:choice", vec![0]))
        .await
        .is_err());
    assert_eq!(held(&rig.a, "coal").await?, 0);
    rig.handle.abort();
    Ok(())
}

#[tokio::test]
async fn team_sharing_idempotent_claims_and_far_coord_visit() -> Result<()> {
    assert!(i32::try_from(FAR_X).is_err() && i32::try_from(FAR_Z).is_err());
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), TEAM_BOOK)?;
    seed_two(&dir, &blocks, true, |reg, s| {
        s.inv.inv.set(0, Some(stack(reg, "plank", 2)));
    })?;
    let rig = start(&dir, &id, true).await?;
    let rev = sync(&rig.a, 0, None).await?.revision;
    assert_eq!(rounds(&sync(&rig.b, 0, None).await?, "test:far_visit"), 0);
    let (_, lease) = rig.a.update_presence(Mode::Tcp, Default::default()).await?;
    let pose = PlayerMove {
        lease: lease.lease,
        sequence: 1,
        pose: Some(lease.pose),
    };
    rig.a.update_presence(Mode::Tcp, pose).await?;
    rig.a
        .submit_server_command(Mode::Tcp, OpId(1), "/team survey")
        .await?;
    rig.a
        .submit_server_command(Mode::Tcp, OpId(2), "/team invite 8 member")
        .await?;
    rig.a
        .submit_server_command(Mode::Tcp, OpId(3), &format!("/tp {FAR_X} 1 {FAR_Z}"))
        .await?;
    let mut reached = false;
    for _ in 0..30 {
        rig.auth.tick()?;
        if rounds(&sync(&rig.a, rev, None).await?, "test:far_visit") == 1 {
            reached = true;
            break;
        }
    }
    assert!(reached, "64-bit far Coord visit should complete");
    assert_eq!(rounds(&sync(&rig.b, rev, None).await?, "test:far_visit"), 1);
    sync(&rig.a, rev, claim("test:far_visit", vec![])).await?;
    sync(&rig.b, rev, claim("test:far_visit", vec![])).await?;
    assert!(sync(&rig.a, rev, claim("test:far_visit", vec![]))
        .await
        .is_err());
    assert!(sync(&rig.b, rev, claim("test:far_visit", vec![]))
        .await
        .is_err());
    assert_eq!((coins(&rig.a).await?, coins(&rig.b).await?), (20, 20));
    let done = sync(&rig.b, rev, submit("test:coop_submit")).await?;
    assert_eq!(rounds(&done, "test:coop_submit"), 1);
    assert_eq!(
        rounds(&sync(&rig.a, rev, None).await?, "test:coop_submit"),
        1
    );
    sync(&rig.a, rev, claim("test:coop_submit", vec![])).await?;
    sync(&rig.b, rev, claim("test:coop_submit", vec![])).await?;
    assert!(sync(&rig.a, rev, claim("test:coop_submit", vec![]))
        .await
        .is_err());
    assert_eq!((coins(&rig.a).await?, coins(&rig.b).await?), (30, 30));
    rig.handle.abort();
    Ok(())
}
