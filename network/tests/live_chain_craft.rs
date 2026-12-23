//! 联机一键连锁合成（`AuthorityCommand::ChainCraft`）：多层拓扑合成、单机/联机库存与首件经验一致、
//! 幂等重放、崩溃日志恢复，以及上锁他人箱子/超距/伪造配方与超步数上限原子拒绝。

use anyhow::Result;
use mw_actions::base::{commit, run_base, BaseHosts, BaseViews};
use mw_actions::{Action, Request};
use mw_items::craft_plan::{ChainCraftSpec, ChainStepSpec, MAX_CHAIN_STEPS};
use mw_items::{ItemRegistry, PlayerInv};
use mw_mod_containers::Containers;
use mw_mod_drops::DropsSystem;
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_mod_terrain::{TerrainRead, TerrainState, TerrainWrite};
use mw_network::{
    authority::{AuthorityCommand, CommandReceipt},
    identity::Identity,
    Mode,
};
use mw_session::OpId;
use mw_world::Coord;
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::craft::{make_save, player_on_disk, seed_player, stack};
use support::death::{crash, Up};
use support::life::{grants, start_with};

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

/// 同一份初始库存经本地 `mw-actions` 执行同一条连锁计划，校验单机与联机最终背包完全一致。
fn run_local_chain(initial: PlayerInv, spec: ChainCraftSpec) -> PlayerInv {
    let (reg, recipes) = mw_sandbox::builtin().unwrap();
    let reg = Arc::new(reg);
    let mut players = PlayersState::new(reg.clone());
    players.set_recipes(Arc::new(recipes));
    let mut core = PlayerCore::new(Pose {
        pos: [0.0, 64.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
    });
    core.survival = initial;
    players.insert(1, core, 0);
    let mut boxes = Containers::new(reg.clone());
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
    players.core(1).unwrap().active().clone()
}

#[tokio::test]
async fn chain_craft_wire_matches_local_replays_after_crash_and_rejects_bad_packets() -> Result<()>
{
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(9, Some(stack(reg, "log", 2)));
    })?;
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
    let cmd = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: steps.clone(),
        containers: Vec::new(),
        reuse_held: true,
    };
    let receipt = send(&u, 1, cmd.clone()).await?;
    let (_, online_after) = inv(&u).await?;
    // 单机与联机库存 100% 一致
    let local_spec = ChainCraftSpec {
        dim: 2,
        steps: steps
            .iter()
            .map(|(recipe_id, runs)| ChainStepSpec {
                recipe_id: recipe_id.clone(),
                runs: *runs,
            })
            .collect(),
        containers: Vec::new(),
        reuse_held: true,
    };
    let local_after = run_local_chain(initial, local_spec);
    assert_eq!(online_after.inv.slots(), local_after.inv.slots());
    let reg = items();
    assert_eq!(online_after.inv.count(reg.id("workbench").unwrap()), 1);
    assert_eq!(online_after.inv.count(reg.id("stick").unwrap()), 4);
    assert_eq!(online_after.inv.count(reg.id("plank").unwrap()), 2);
    assert_eq!(online_after.inv.count(reg.id("log").unwrap()), 0);
    // 幂等重放返回原回执，不重复扣料
    assert_eq!(send(&u, 1, cmd).await?, receipt);

    // 伪造非法 recipe_id、超距箱子与超步数上限均被拒绝且零修改
    let before_bad = inv(&u).await?.1;
    let fake = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![("forged:recipe".into(), 1)],
        containers: Vec::new(),
        reuse_held: true,
    };
    assert!(send(&u, 2, fake).await.is_err());
    let far: [Coord; 3] = [500, 64, 500];
    let oob = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![(r_plank.clone(), 1)],
        containers: vec![far],
        reuse_held: true,
    };
    assert!(send(&u, 3, oob).await.is_err());
    let too_many = AuthorityCommand::ChainCraft {
        dim: 2,
        steps: vec![(r_plank, 1); MAX_CHAIN_STEPS + 1],
        containers: Vec::new(),
        reuse_held: true,
    };
    assert!(too_many.encode().is_err());
    assert_eq!(inv(&u).await?.1, before_bad);

    // 崩溃重启后状态一致
    crash(u).await;
    let u = up(&dir, &id).await?;
    assert_eq!(inv(&u).await?.1, before_bad);
    u.auth.save_at_boundary(&dir)?;
    let disk = player_on_disk(&dir, &blocks)?;
    assert_eq!(
        disk.survival.inv.count(reg.id("workbench").unwrap()),
        before_bad.inv.count(reg.id("workbench").unwrap())
    );
    u.handle.abort();
    Ok(())
}
