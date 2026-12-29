//! 附近可用箱子合成取料与 `MWB2` 库存汇总：客户端传空容器名单时，服务端按触达范围与锁权限
//! 自动选用附近可用箱子，支持 `+` 填料与一键连锁合成且严格守恒；上锁、超距与熔炉均不参与。

use anyhow::Result;
use mw_items::fill_plan::FillMode;
use mw_items::{ItemRegistry, PlayerInv};
use mw_mod_containers::{
    Access, Burn, Chest, Containers, Locks, CHEST_SLOTS, FURNACE_SLOTS, LOCKS_STATE,
};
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
use support::craft::{make_save, seed_player, stack};
use support::death::Up;
use support::life::{grants, start_with};

/// 玩家 `SPOT = [2.5, 1.0, 2.5]` 触达内可用箱子、他人上锁箱子、超距箱子与触达内熔炉。
const UNLOCKED_NEAR: [Coord; 3] = [3, 1, 2];
const LOCKED_NEAR: [Coord; 3] = [2, 1, 3];
const FAR_CHEST: [Coord; 3] = [20, 1, 20];
const FURNACE_NEAR: [Coord; 3] = [3, 1, 3];
const OTHER_OWNER: u64 = 99;

fn items() -> ItemRegistry {
    mw_sandbox::builtin().unwrap().0
}

fn find_recipe(out_key: &str, ing_key: &str) -> String {
    let (reg, recipes) = mw_sandbox::builtin().unwrap();
    let out = reg.id(out_key).unwrap();
    let ing = reg.id(ing_key).unwrap();
    recipes
        .makers(out)
        .into_iter()
        .find(|r| r.is_grid() && r.ingredients().iter().all(|s| s.item == ing))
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

async fn inv(u: &Up) -> Result<PlayerInv> {
    let (_, snap) = u.client.fetch_inventory(Mode::Tcp).await?;
    Ok(mw_player_store::decode_inv(&items(), &snap.data)?)
}

fn chest_with(reg: &Arc<ItemRegistry>, slots: &[(usize, &str, u32)]) -> Chest {
    let mut cells = vec![None; CHEST_SLOTS];
    for &(i, key, n) in slots {
        cells[i] = Some(stack(reg, key, n));
    }
    Chest::from_slots(cells, reg.clone())
}

fn seed_world_containers(dir: &Path, blocks: &Registry) -> Result<()> {
    let reg = Arc::new(items());
    let mut boxes = Containers::new(reg.clone());
    boxes.insert(UNLOCKED_NEAR, chest_with(&reg, &[(0, "log", 2)]));
    boxes.insert(LOCKED_NEAR, chest_with(&reg, &[(0, "log", 5)]));
    boxes.insert(FAR_CHEST, chest_with(&reg, &[(0, "log", 7)]));
    let mut f_slots = vec![None; FURNACE_SLOTS];
    f_slots[0] = Some(stack(&reg, "log", 9));
    boxes.insert(
        FURNACE_NEAR,
        Chest::furnace(f_slots, Burn::default(), reg.clone()),
    );
    let mut locks = Locks::default();
    let mut access = Access::placed(OTHER_OWNER);
    assert!(access.install(OTHER_OWNER, true));
    locks.set(LOCKED_NEAR, Some(access.into()));
    let mut store = DirStore::open(dir, blocks)?;
    store.begin_batch();
    store.write_state("chests", &boxes.encode().unwrap())?;
    store.write_state("furnaces", &boxes.encode_furnaces().unwrap())?;
    store.write_state(LOCKS_STATE, &locks.encode().unwrap())?;
    store.flush()?;
    Ok(())
}

fn stored_furnaces(dir: &Path, blocks: &Registry) -> Result<Containers> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    let bytes = store.read_state("furnaces")?.expect("furnaces domain");
    let mut all = Containers::new(Arc::new(items()));
    all.decode_furnaces(&bytes)
        .map_err(|e| anyhow::anyhow!(e))?;
    Ok(all)
}

#[tokio::test]
async fn empty_container_list_pulls_only_reachable_unlocked_chests_and_reports_stock() -> Result<()>
{
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |_reg, _s| {})?;
    seed_world_containers(&dir, &blocks)?;
    let u = up(&dir, &id).await?;
    let reg = items();
    let log = reg.id("log").unwrap();
    let plank = reg.id("plank").unwrap();
    let stick = reg.id("stick").unwrap();
    let r_plank = find_recipe("plank", "log");
    let r_stick = find_recipe("stick", "plank");

    // 1. 仅上报触达内、有权限、非熔炉的可用箱子库存。
    let (_, stock) = u.client.fetch_nearby_stock(Mode::Tcp).await?;
    assert_eq!(stock, vec![("log".to_owned(), 2)]);

    // 2. 空名单 `FillGrid` 由服务端自动取料，数量严格守恒。
    send(
        &u,
        1,
        AuthorityCommand::FillGrid {
            recipe_id: r_plank.clone(),
            dim: 2,
            mode: FillMode::Once.code(),
            containers: Vec::new(),
        },
    )
    .await?;
    let after_fill = inv(&u).await?;
    assert_eq!(after_fill.grid.count(log), 1);
    assert_eq!(after_fill.inv.count(log), 0);
    assert_eq!(
        u.client.fetch_nearby_stock(Mode::Tcp).await?.1,
        vec![("log".to_owned(), 1)]
    );

    // 3. 合成消耗格内 1 根原木后，空名单 `ChainCraft` 自动从附近箱子取走剩余 1 根原木。
    send(&u, 2, AuthorityCommand::Craft { dim: 2, mode: 1 }).await?;
    send(
        &u,
        3,
        AuthorityCommand::ChainCraft {
            dim: 2,
            steps: vec![(r_plank.clone(), 1), (r_stick.clone(), 1)],
            containers: Vec::new(),
            reuse_held: true,
        },
    )
    .await?;
    let after_chain = inv(&u).await?;
    assert_eq!(after_chain.inv.count(log), 0);
    // 第一轮 4 木板 + 第二轮 4 木板 - 做木棍消耗 2 木板 = 6 木板，另得 4 木棍。
    assert_eq!(after_chain.inv.count(plank), 6);
    assert_eq!(after_chain.inv.count(stick), 4);
    assert!(u.client.fetch_nearby_stock(Mode::Tcp).await?.1.is_empty());

    // 4. 可用箱子空后，上锁、超距与熔炉里的原木均不可取，拒绝且零改动。
    assert!(send(
        &u,
        4,
        AuthorityCommand::FillGrid {
            recipe_id: r_plank.clone(),
            dim: 2,
            mode: FillMode::Once.code(),
            containers: Vec::new(),
        }
    )
    .await
    .is_err());
    assert!(send(
        &u,
        5,
        AuthorityCommand::ChainCraft {
            dim: 2,
            steps: vec![(r_plank, 1)],
            containers: Vec::new(),
            reuse_held: true,
        }
    )
    .await
    .is_err());
    assert_eq!(inv(&u).await?, after_chain);

    // 5. 落盘核对：只有可用箱子扣光，上锁箱子、超距箱子与熔炉均原封不动。
    u.auth.save_at_boundary(&dir)?;
    let chests_after = stored(&dir, &blocks)?;
    assert_eq!(held(&chests_after, UNLOCKED_NEAR, "log"), Some(0));
    assert_eq!(held(&chests_after, LOCKED_NEAR, "log"), Some(5));
    assert_eq!(held(&chests_after, FAR_CHEST, "log"), Some(7));
    let furnaces_after = stored_furnaces(&dir, &blocks)?;
    assert_eq!(held(&furnaces_after, FURNACE_NEAR, "log"), Some(9));
    u.handle.abort();
    Ok(())
}
