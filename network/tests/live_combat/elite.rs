//! 服务端击倒精英敌怪：掉两份骨头，经济账本签发并开出奖励袋，随存档写出。

use super::rig::{self, Rig, SEED, TICKET, TICK_MS};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_mod_combat::host::{
    ActorInfo, ActorLookup, Cell, CombatHost, Ground, COMBAT_STATE_DOMAIN, MOB_WANDERER_KIND,
};
use mw_network::authority::{
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, Residency, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta, ENVIRONMENT_DOMAIN};
use mw_session::PlayerId;
use mw_world::environment::{Environment, TimeOfDay, DEFAULT_DAY_MS};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};
use std::path::Path;

/// 离原点超过 64 格才可能刷出精英，所以出生点放在这么远。
const SPAWN_X: i64 = 200;
const DIRT: BlockId = BlockId(1);

struct Nobody;
impl ActorLookup for Nobody {
    fn actor(&self, _: u64) -> Option<ActorInfo> {
        None
    }
}

/// 夜里的露天平地。
struct Flat;
impl Ground for Flat {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell::whole(p[1] == 0, false))
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

/// 出生点周围 3x3 个区块。
fn chunks() -> Vec<ChunkPos> {
    (11..=13)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, 0, z)))
        .collect()
}

/// 从第 `n` 个刷怪序号开始、玩家 7 已出过手（新手保护结束）的战斗状态。
fn struck_at(n: u64) -> Vec<u8> {
    let mut w = mw_runtime::Writer::new();
    w.u32(1).u64(n).u64(0).u32(0);
    let mut host = CombatHost::open(SEED as u64, 0, Some(&w.finish()), &Nobody)
        .unwrap()
        .0;
    host.player_struck(0, 7);
    host.save()
}

/// 找一个掷出精英近战敌怪的刷怪序号，只是用来挑场景。
fn elite_counter() -> u64 {
    let feet = [SPAWN_X as f64 + 0.5, 1.0, 0.5];
    (0..10_000)
        .find(|&n| {
            let host = CombatHost::open(SEED as u64, 0, Some(&struck_at(n)), &Nobody)
                .unwrap()
                .0;
            host.plan_spawn(5_000, 0, feet, &Flat).is_some_and(|p| {
                p.kind == MOB_WANDERER_KIND && p.residency == Residency::Persistent
            })
        })
        .expect("骰序里总有精英")
}

fn make_save(dir: &Path, state: &[u8]) -> Result<()> {
    let blocks = rig::registry();
    let meta = WorldMeta {
        spawn: Some([SPAWN_X, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), DIRT);
        }
    }
    for pos in chunks() {
        store.put(pos, &chunk);
    }
    let mut env = Environment::new(DEFAULT_DAY_MS).map_err(anyhow::Error::msg)?;
    env.set_time_of_day(TimeOfDay::Midnight.phase_ms(DEFAULT_DAY_MS));
    store.write_state(ENVIRONMENT_DOMAIN, &env.to_bytes())?;
    store.write_state(COMBAT_STATE_DOMAIN, state)?;
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(())
}

async fn elite_rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, &struck_at(elite_counter()))?;
    let packs = vec![mw_mod_combat::MANIFEST, mw_mod_economy::MANIFEST];
    let items = std::sync::Arc::new(super::items::item_table(&packs));
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for pos in chunks() {
        grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, pos)?;
    }
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = TICK_MS;
    cfg.packs = packs;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks: rig::registry(),
        items,
        auth,
        client,
        op: 1000.into(),
        view: Default::default(),
    })
}

/// 此刻看得到的近战敌怪编号。
async fn wanderers(r: &Rig) -> Result<Vec<u64>> {
    let mut view = r.view.lock().await;
    r.client
        .fetch_wildlife(Mode::Tcp, &mut view, &chunks())
        .await?;
    let actors = view.view().map(|v| v.actors).unwrap_or_default();
    let mobs = actors.into_iter().filter(|a| a.kind == MOB_WANDERER_KIND);
    Ok(mobs.map(|a| a.id).collect())
}

#[tokio::test]
async fn killing_an_elite_issues_its_bag_into_the_saved_ledger() -> Result<()> {
    let r = elite_rig().await?;
    r.join().await?;
    r.tick(5)?;
    let id = *wanderers(&r).await?.first().context("第五秒刷出精英")?;
    r.give("iron_sword", 1).await?;
    r.select(0).await?;
    for _ in 0..60 {
        if !wanderers(&r).await?.contains(&id) {
            break;
        }
        // 够不着、冷却中或无敌时这一下被拒，下一轮再打。
        let _ = r.attack(id).await;
        r.tick(2)?;
    }
    assert_eq!(r.combat()?.view().kills, 1);
    let (_, count) = r.saved()?;
    assert!(count("bone") >= 2, "精英掉两份");
    // 账本域已写出，且这只怪的签发键已记入：再结算同一只怪不会再发袋。
    let mut ledger = r.economy()?.context("账本域应已落盘")?;
    let again = ledger.elite_kill(1_000_000, (id, 7), (2, 0));
    assert!(
        !matches!(&again, Ok(items) if !items.is_empty()),
        "{again:?}"
    );
    Ok(())
}
