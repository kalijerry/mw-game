//! 调试器 I2 端到端集成测试：把“超出触达”的攻击打包为 `.mwbundle`，
//! 在干净本地权威服务上按游戏时间重放，核对拒绝原因、数值、状态域与篡改分歧定位。
#![cfg(feature = "combat")]

use anyhow::{ensure, Result};
use mw_mod_combat::host::{
    ActorInfo, ActorLookup, CombatHost, COMBAT_STATE_DOMAIN, MOB_WANDERER_KIND,
};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
    PlayerMove, RefuseRule, WildlifeClient,
};
use mw_network::Mode;
use mw_optrace::bundle::replay::{
    capture_slice, compare_steps, embed_into, extract_from, format_report, ExpectedStep,
    ReplayBundle, ReplayStep, SCOPE_NOTE,
};
use mw_optrace::bundle::{self, SnapshotBundle};
use mw_optrace::ServerOp;
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta, ENVIRONMENT_DOMAIN};
use mw_session::{OpId, PlayerId};
use mw_trace_model::states::{Part, Track};
use mw_world::environment::{Environment, TimeOfDay, DEFAULT_DAY_MS};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [0x52; 32];
const PLAYER: PlayerId = PlayerId(7);
const SEED: i64 = 11;
const TICK_MS: u32 = 1000;

struct Nobody;
impl ActorLookup for Nobody {
    fn actor(&self, _: u64) -> Option<ActorInfo> {
        None
    }
}

fn chunks() -> Vec<ChunkPos> {
    (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, 0, z)))
        .collect()
}

fn make_combat_save(dir: &Path) -> Result<()> {
    let mut blocks = mw_world::Registry::new();
    blocks
        .register(BlockDef::solid("base:dirt", 1))
        .map_err(anyhow::Error::msg)?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    store.begin_batch();
    for pos in chunks() {
        store.put(pos, &chunk);
    }
    let mut env = Environment::new(DEFAULT_DAY_MS).map_err(anyhow::Error::msg)?;
    env.set_time_of_day(TimeOfDay::Midnight.phase_ms(DEFAULT_DAY_MS));
    store.write_state(ENVIRONMENT_DOMAIN, &env.to_bytes())?;
    let mut combat = CombatHost::open(SEED as u64, 0, None, &Nobody)
        .map_err(anyhow::Error::msg)?
        .0;
    combat.player_struck(0, PLAYER.0);
    store.write_state(COMBAT_STATE_DOMAIN, &combat.save())?;
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .map_err(|e| anyhow::anyhow!("{e:?}"))?
        .save(&mut store)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    store.flush()?;
    Ok(())
}

fn open_clean_local(dir: &Path, tick_ms: u32) -> Result<Arc<AuthorityService>> {
    let mut grants = AuthorityGrants::new();
    for pos in chunks() {
        grants.grant(hash_ticket(&TICKET), PLAYER, 1, pos)?;
    }
    let mut cfg = AuthorityConfig::new(dir, grants);
    cfg.tick_ms = tick_ms;
    cfg.packs = vec![mw_mod_combat::MANIFEST, mw_mod_economy::MANIFEST];
    let auth = AuthorityService::open(cfg)?;
    auth.share_op_records(true);
    Ok(auth)
}

async fn enter(client: &LiveClient) -> Result<()> {
    let (_, spawn) = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let first = PlayerMove {
        lease: spawn.lease,
        sequence: 1,
        pose: Some(spawn.pose),
    };
    client.update_presence(Mode::Tcp, first).await?;
    Ok(())
}

async fn capture_out_of_reach_bundle() -> Result<Vec<u8>> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    make_combat_save(&save_dir)?;
    // 在启动服务前抓取纯净的起点世界切片。
    let files = capture_slice(&save_dir)?;

    let auth = open_clean_local(&save_dir, TICK_MS)?;
    let client = LiveClient::local(auth.clone(), TICKET);
    enter(&client).await?;
    for _ in 0..5 {
        auth.tick()?;
    }
    let game_ms = auth.stage(|s| Ok(s.now_ms()))?;
    let mut view = WildlifeClient::default();
    client
        .fetch_wildlife(Mode::Tcp, &mut view, &chunks())
        .await?;
    let mob_id = view
        .view()
        .map(|v| v.actors)
        .unwrap_or_default()
        .into_iter()
        .find(|a| a.kind == MOB_WANDERER_KIND)
        .expect("第 5 秒应刷出敌怪")
        .id;
    let cmd = AuthorityCommand::Attack {
        actor_id: mob_id,
        seen: None,
        at_ms: 0,
    };
    let op = OpId(1000);
    assert!(client.submit_command(Mode::Tcp, op, &cmd).await.is_err());
    let server = client
        .fetch_op_records(Mode::Tcp, &[op.0])
        .await?
        .expect("已开启共享")[0];
    let domains = auth.stage(|s| s.state_domains())?;
    auth.close();

    let reject = server.reject.expect("应记录超出触达拒绝");
    ensure!(usize::from(reject.rule) == RefuseRule::OutOfReach as usize);
    ensure!(reject.actual > reject.limit);

    let replay = ReplayBundle {
        tick_ms: TICK_MS,
        player_id: PLAYER.0,
        spawn: [0, 0, 0],
        packs: vec!["combat".to_owned(), "economy".to_owned()],
        chunks: chunks().into_iter().map(|c| [c.x, c.y, c.z]).collect(),
        files,
        steps: vec![ReplayStep {
            game_ms,
            op: op.0,
            cmd_bytes: cmd.encode()?,
            presence: None,
            expected: Some(ExpectedStep { server, domains }),
        }],
    };
    let mut snap = SnapshotBundle::default();
    embed_into(&mut snap, &replay)?;
    Ok(bundle::encode(&snap))
}

async fn replay_bytes(raw: &[u8]) -> Result<(Vec<ServerOp>, Track, Track)> {
    let snap = bundle::decode(raw)?;
    let replay = extract_from(&snap)?.expect("应包含重放载荷");
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    replay.materialize_slice(&save_dir)?;
    let auth = open_clean_local(&save_dir, replay.tick_ms)?;
    let client = LiveClient::local(auth.clone(), TICKET);
    enter(&client).await?;

    let mut actual_ops = Vec::new();
    let mut exp_track = Track::new();
    let mut act_track = Track::new();
    for step in &replay.steps {
        let now_ms = auth.stage(|s| Ok(s.now_ms()))?;
        if step.game_ms > now_ms {
            for _ in 0..((step.game_ms - now_ms) / u64::from(replay.tick_ms)) {
                auth.tick()?;
            }
        }
        let cmd = AuthorityCommand::decode(&step.cmd_bytes)?;
        let _ = client.submit_command(Mode::Tcp, OpId(step.op), &cmd).await;
        let rec = client
            .fetch_op_records(Mode::Tcp, &[step.op])
            .await?
            .expect("已开启共享")[0];
        actual_ops.push(rec);
        if let Some(exp) = &step.expected {
            let act_domains: BTreeMap<String, Vec<u8>> = auth.stage(|s| s.state_domains())?;
            exp_track.push((step.game_ms, exp.domains.clone()));
            act_track.push((step.game_ms, act_domains));
        }
    }
    auth.close();
    Ok((actual_ops, exp_track, act_track))
}

#[tokio::test]
async fn out_of_reach_attack_replays_cleanly_and_tampering_pinpoints_first_diff() -> Result<()> {
    let raw = capture_out_of_reach_bundle().await?;
    let snap = bundle::decode(&raw)?;
    let replay = extract_from(&snap)?.expect("replay");

    // 1. 原包在干净本地服务上重放：拒绝原因、数值、状态域全部一致。
    let (actual_ops, exp_track, act_track) = replay_bytes(&raw).await?;
    let cmp = compare_steps(&replay.steps, &actual_ops);
    assert!(cmp.matched, "重放应一致：{cmp:?}");
    let reject = actual_ops[0].reject.expect("拒绝记录");
    assert_eq!(usize::from(reject.rule), RefuseRule::OutOfReach as usize);
    assert!(reject.actual > reject.limit);
    let part = Part::new(&exp_track, &act_track);
    assert!(part.first().is_none(), "状态域应一致：{:?}", part.first());
    let report = format_report(
        &cmp,
        Some(&format!(
            "状态域一致：{} 个系统，核对 {} 个时间点。",
            part.rows.len(),
            part.times.len()
        )),
    );
    assert!(report.contains(SCOPE_NOTE));
    println!("=== 样例输出（一致）===\n{report}");

    // 2. 刻意篡改预期 reject.actual，能准确指出第 0 步与分歧字段。
    let mut tampered = replay.clone();
    tampered.steps[0]
        .expected
        .as_mut()
        .unwrap()
        .server
        .reject
        .as_mut()
        .unwrap()
        .actual += 250.0;
    let mut tampered_snap = SnapshotBundle::default();
    embed_into(&mut tampered_snap, &tampered)?;
    let (act2, _, _) = replay_bytes(&bundle::encode(&tampered_snap)).await?;
    let diff = compare_steps(&tampered.steps, &act2);
    assert!(!diff.matched);
    let first = diff.first_diff.as_ref().expect("应报出第一处分歧");
    assert_eq!(first.step_index, 0);
    assert_eq!(first.op, 1000);
    assert_eq!(first.game_ms, 5_000);
    assert_eq!(first.field, "reject.actual");
    let diff_report = format_report(&diff, None);
    assert!(diff_report.contains("reject.actual"));
    assert!(diff_report.contains(SCOPE_NOTE));
    println!("=== 样例输出（篡改 reject.actual）===\n{diff_report}");

    // 3. 刻意篡改预期 combat_state 域字节，复用 mw_trace_model::states::Part 报出域名与字节偏移。
    let mut tampered_dom = replay.clone();
    let bytes = tampered_dom.steps[0]
        .expected
        .as_mut()
        .unwrap()
        .domains
        .get_mut(COMBAT_STATE_DOMAIN)
        .expect("应含 combat_state 域");
    bytes[0] ^= 0xFF;
    let mut dom_snap = SnapshotBundle::default();
    embed_into(&mut dom_snap, &tampered_dom)?;
    let (_, et3, at3) = replay_bytes(&bundle::encode(&dom_snap)).await?;
    let part3 = Part::new(&et3, &at3);
    let (at_ms, rows) = part3.first().expect("应检出状态域分歧");
    assert_eq!(at_ms, 5_000);
    assert!(rows
        .iter()
        .any(|r| r.name == COMBAT_STATE_DOMAIN && r.first.is_some_and(|f| f.offset == 0)));
    Ok(())
}
