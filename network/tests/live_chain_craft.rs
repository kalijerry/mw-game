//! 联机一键连锁合成（`AuthorityCommand::ChainCraft`）：多层拓扑合成、邻近未上锁箱子取料与
//! 单机/联机库存及首件经验一致、幂等重放、崩溃日志恢复，以及上锁他人箱子/超距/伪造配方与超上限拒绝。

use anyhow::Result;
use mw_actions::base::{commit, run_base, BaseHosts, BaseViews};
use mw_actions::enchant::{inv_counts, XpTracker};
use mw_actions::{Action, Request};
use mw_items::craft_plan::{ChainCraftSpec, ChainStepSpec, MAX_CHAIN_STEPS};
use mw_items::{ItemRegistry, PlayerInv};
use mw_mod_containers::{Access, Chest, Containers, Locks, CHEST_SLOTS, LOCKS_STATE};
use mw_mod_drops::DropsSystem;
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_mod_terrain::{TerrainRead, TerrainState, TerrainWrite};
use mw_network::{
    authority::{AuthorityCommand, CommandReceipt},
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_session::OpId;
use mw_world::{Coord, Registry};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::chests::{held, stored};
use support::craft::{make_save, player_on_disk, seed_player, stack, SPOT};
use support::death::{crash, Up};
use support::life::{grants, start_with};

/// 玩家 `SPOT = [2.5, 1.0, 2.5]` 触达内的未上锁箱子与他人上锁箱子坐标。
const UNLOCKED_CHEST: [Coord; 3] = [3, 1, 2];
const LOCKED_CHEST: [Coord; 3] = [2, 1, 3];
const OTHER_OWNER: u64 = 99;

fn items() -> ItemRegistry {
    mw_sandbox::builtin().unwrap().0
}

fn find_recipe(out_key: &str, ing_key: Option<&str>) -> String {
    let (reg, recipes) = mw_sandbox::builtin().unwrap();
    let out = reg.id(out_key).unwrap();
    let want_ing = ing_key.map(|k| reg.id(k).unwrap());
    recipes
        .makers(out)
        .into_iter()
        .find(|r| {
            r.is_grid() && want_ing.is_none_or(|i| r.ingredients().iter().all(|s| s.item == i))
        })
        .expect("builtin recipe")
        .id
        .clone()
}

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    Ok(start_with(dir, id, grants(false)?, |_| ()).await?.0)
}

async fn send(u: &Up, op: u64, cmd: AuthorityCommand) -> Result<CommandReceipt> {
    Ok(u.client.submit_command(Mode::Tcp, OpId(op), &cmd).await?.1)
}

async fn inv(u: &Up) -> Result<(u64, PlayerInv)> {
    let (_, snap) = u.client.fetch_inventory(Mode::Tcp).await?;
    Ok((
        snap.revision,
        mw_player_store::decode_inv(&items(), &snap.data)?,
    ))
}

fn chest_with(reg: &Arc<ItemRegistry>, slots: &[(usize, &str, u32)]) -> Chest {
    let mut cells = vec![None; CHEST_SLOTS];
    for &(i, key, n) in slots {
        cells[i] = Some(stack(reg, key, n));
    }
    Chest::from_slots(cells, reg.clone())
}

fn seed_chests(dir: &Path, blocks: &Registry) -> Result<()> {
    let reg = Arc::new(items());
    let mut boxes = Containers::new(reg.clone());
    boxes.insert(UNLOCKED_CHEST, chest_with(&reg, &[(0, "log", 1)]));
    boxes.insert(LOCKED_CHEST, chest_with(&reg, &[(0, "log", 2)]));
    let mut locks = Locks::default();
    let mut access = Access::placed(OTHER_OWNER);
    assert!(access.install(OTHER_OWNER, true));
    locks.set(LOCKED_CHEST, Some(access.into()));
    let mut store = DirStore::open(dir, blocks)?;
    store.begin_batch();
    store.write_state("chests", &boxes.encode().unwrap())?;
    store.write_state(LOCKS_STATE, &locks.encode().unwrap())?;
    store.flush()?;
    Ok(())
}

struct EmptyTerrain;
impl TerrainRead for EmptyTerrain {
    fn block(&self, _pos: [Coord; 3]) -> Option<mw_world::BlockId> {
        None
    }
    fn chunk_rev(&self, _chunk: [Coord; 3]) -> Option<u64> {
        Some(0)
    }
    fn break_spec(&self, _block: mw_world::BlockId) -> Option<mw_mod_terrain::BreakSpec> {
        None
    }
    fn solid(&self, _pos: [Coord; 3]) -> bool {
        false
    }
    fn replaceable(&self, _pos: [Coord; 3]) -> bool {
        false
    }
    fn block_id(&self, _name: &str) -> Option<mw_world::BlockId> {
        None
    }
}
impl TerrainWrite for EmptyTerrain {
    fn set(&mut self, _pos: [Coord; 3], _block: mw_world::BlockId) {}
}

/// 同一份初始背包与附近箱子经本地 `mw-actions` 执行同一连锁计划，返回最终背包、箱子剩余原木与首件历练。
fn run_local_chain(
    initial: PlayerInv,
    chest_logs: Option<([Coord; 3], u32)>,
    spec: ChainCraftSpec,
) -> (PlayerInv, Option<u32>, u64) {
    let (reg, recipes) = mw_sandbox::builtin().unwrap();
    let reg = Arc::new(reg);
    let before = inv_counts(&initial, &reg);
    let mut players = PlayersState::new(reg.clone());
    players.set_recipes(Arc::new(recipes));
    let mut core = PlayerCore::new(Pose {
        pos: SPOT,
        yaw: 0.0,
        pitch: 0.0,
    });
    core.survival = initial;
    players.insert(1, core, 0);
    let mut boxes = Containers::new(reg.clone());
    if let Some((pos, n)) = chest_logs {
        boxes.insert(pos, chest_with(&reg, &[(0, "log", n)]));
    }
    let mut drops = DropsSystem::empty().with_items(reg.clone());
    let mut terrain = TerrainState::default();
    let mut store = EmptyTerrain;
    let views = BaseViews {
        player: &players,
        terrain: &EmptyTerrain,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let req = Request {
        player: 1,
        op: 1,
        now_ms: 0,
        seq: 1,
        action: Action::ChainCraft(spec),
        expect: Vec::new(),
    };
    let out = run_base(&views, &req).unwrap();
    let mut hosts = BaseHosts {
        players: &mut players,
        terrain_store: &mut store,
        terrain: &mut terrain,
        containers: &mut boxes,
        drops: &mut drops,
    };
    commit(out.stages, req.action.kind(), &mut hosts, 0);
    let after_inv = players.core(1).unwrap().active().clone();
    let after = inv_counts(&after_inv, &reg);
    let mut tracker = XpTracker::default();
    let xp = tracker.claim_first_craft_diff(1, &before, &after, &reg);
    let chest_left = chest_logs.and_then(|(pos, _)| held(&boxes, pos, "log"));
    (after_inv, chest_left, xp)
}

#[tokio::test]
async fn chain_craft_wire_matches_local_with_chest_xp_crash_and_lock_rejection() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(9, Some(stack(reg, "log", 1)));
    })?;
    seed_chests(&dir, &blocks)?;
    let u = up(&dir, &id).await?;
    let (_, initial) = inv(&u).await?;
    let r_plank = find_recipe("plank", Some("log"));
    let r_stick = find_recipe("stick", Some("plank"));
    let r_bench = find_recipe("workbench", Some("plank"));
    let steps = vec![
        (r_plank.clone(), 2),
        (r_stick.clone(), 1),
        (r_bench.clone(), 1),
    ];

    // 1. 他人已上锁箱子：服务端 `locks.allows` 整笔拒绝，背包与箱子零改动
    let locked_cmd = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: steps.clone(),
        containers: vec![LOCKED_CHEST],
        reuse_held: true,
    };
    assert!(send(&u, 1, locked_cmd).await.is_err());
    assert_eq!(inv(&u).await?.1, initial);

    // 2. 邻近未上锁箱子 + 背包多源取料：触发 `exec_act_commit::commit` 与首件经验合并
    let cmd = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: steps.clone(),
        containers: vec![UNLOCKED_CHEST],
        reuse_held: true,
    };
    let receipt = send(&u, 2, cmd.clone()).await?;
    let (_, online_after) = inv(&u).await?;
    let local_spec = ChainCraftSpec {
        dim: 2,
        steps: steps
            .iter()
            .map(|(recipe_id, runs)| ChainStepSpec {
                recipe_id: recipe_id.clone(),
                runs: *runs,
            })
            .collect(),
        containers: vec![UNLOCKED_CHEST],
        reuse_held: true,
    };
    let (local_after, local_chest_left, local_xp) =
        run_local_chain(initial, Some((UNLOCKED_CHEST, 1)), local_spec);
    assert_eq!(online_after.inv.slots(), local_after.inv.slots());
    assert_eq!(local_chest_left, Some(0));
    assert_eq!(local_xp, 15);
    let reg = items();
    assert_eq!(online_after.inv.count(reg.id("workbench").unwrap()), 1);
    assert_eq!(online_after.inv.count(reg.id("stick").unwrap()), 4);
    assert_eq!(online_after.inv.count(reg.id("plank").unwrap()), 2);
    assert_eq!(online_after.inv.count(reg.id("log").unwrap()), 0);
    // 幂等重放返回原回执，不重复扣料
    assert_eq!(send(&u, 2, cmd).await?, receipt);

    // 3. 伪造非法 recipe_id、超距箱子与超步数上限均被拒绝且零修改
    let before_bad = inv(&u).await?.1;
    let fake = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![("forged:recipe".into(), 1)],
        containers: Vec::new(),
        reuse_held: true,
    };
    assert!(send(&u, 3, fake).await.is_err());
    let oob = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![(r_plank.clone(), 1)],
        containers: vec![[500, 64, 500]],
        reuse_held: true,
    };
    assert!(send(&u, 4, oob).await.is_err());
    let too_many = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![(r_plank, 1); MAX_CHAIN_STEPS + 1],
        containers: Vec::new(),
        reuse_held: true,
    };
    assert!(too_many.encode().is_err());
    assert_eq!(inv(&u).await?.1, before_bad);

    // 4. 崩溃重启与落盘核对：背包、未上锁箱子扣除、上锁箱子零改动及首件历练全部一致
    crash(u).await;
    let u = up(&dir, &id).await?;
    assert_eq!(inv(&u).await?.1, before_bad);
    u.auth.save_at_boundary(&dir)?;
    let disk = player_on_disk(&dir, &blocks)?;
    assert_eq!(disk.survival.inv.slots(), local_after.inv.slots());
    assert_eq!(disk.progress.xp, local_xp);
    assert_eq!(disk.progress.total_xp_earned, local_xp);
    let chests_after = stored(&dir, &blocks)?;
    assert_eq!(held(&chests_after, UNLOCKED_CHEST, "log"), Some(0));
    assert_eq!(held(&chests_after, LOCKED_CHEST, "log"), Some(2));
    u.handle.abort();
    Ok(())
}
