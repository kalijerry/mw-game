//! 联机原子配方填料（`AuthorityCommand::FillGrid`）：线协议编解码往返、服务端权威执行、
//! 幂等重放、崩溃日志恢复与原料不足时原子回滚（无幽灵物品）。

use anyhow::Result;
use mw_items::fill_plan::FillMode;
use mw_items::{ItemRegistry, PlayerInv};
use mw_network::{
    authority::{AuthorityCommand, CommandReceipt},
    identity::Identity,
    Mode,
};
use mw_session::OpId;
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::craft::{make_save, player_on_disk, seed_player, stack};
use support::death::{crash, Up};
use support::life::{grants, start_with};

fn items() -> ItemRegistry {
    mw_sandbox::builtin().unwrap().0
}

fn plank_recipe_id() -> String {
    let (reg, recipes) = mw_sandbox::builtin().unwrap();
    let plank = reg.id("plank").unwrap();
    let log = reg.id("log").unwrap();
    recipes
        .makers(plank)
        .into_iter()
        .find(|r| r.is_grid() && r.ingredients().iter().all(|s| s.item == log))
        .expect("builtin plank recipe from log")
        .id
        .clone()
}

fn bench_recipe_id() -> String {
    let (reg, recipes) = mw_sandbox::builtin().unwrap();
    let bench = reg.id("workbench").unwrap();
    recipes
        .makers(bench)
        .into_iter()
        .find(|r| r.is_grid())
        .expect("builtin workbench recipe")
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

#[tokio::test]
async fn fill_grid_over_wire_replays_after_crash_and_rolls_back_on_shortage() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(9, Some(stack(reg, "plank", 10)));
        s.survival.inv.set(0, Some(stack(reg, "log", 2)));
        s.survival.cursor.0 = Some(stack(reg, "berry", 1));
    })?;
    let u = up(&dir, &id).await?;
    let bench = bench_recipe_id();
    let fill_max = AuthorityCommand::FillGrid {
        recipe_id: bench.clone(),
        dim: 2,
        mode: FillMode::MaxBatch.code(),
        containers: Vec::new(),
    };
    let receipt = send(&u, 1, fill_max.clone()).await?;
    // 10 块木板做 2×2 工作台 → 最多 2 批（每格 2 块，剩余 2 块在背包），光标莓果完好无损。
    let (_, after) = inv(&u).await?;
    let reg = items();
    let plank = reg.id("plank").unwrap();
    assert_eq!(after.grid.count(plank), 8);
    assert_eq!(after.inv.count(plank), 2);
    assert_eq!(after.cursor.held(), Some(stack(&reg, "berry", 1)));
    // 幂等重放：同号重试返回原回执，无重复扣料。
    assert_eq!(send(&u, 1, fill_max.clone()).await?, receipt);

    // 模拟并发修改后原料不足：先用掉原木，再对需 4 木板且不足的配方或未知配方请求 → 原子回滚无幽灵物品。
    let plank_r = plank_recipe_id();
    send(
        &u,
        2,
        AuthorityCommand::FillGrid {
            recipe_id: plank_r,
            dim: 2,
            mode: FillMode::MaxBatch.code(),
            containers: Vec::new(),
        },
    )
    .await?;
    // 此时 10 块木板全部回到背包，2 根原木进了合成格；合成消耗掉全部原木。
    send(&u, 3, AuthorityCommand::Craft { dim: 2, mode: 1 }).await?;
    let before_fail = inv(&u).await?.1;
    let missing_cmd = AuthorityCommand::FillGrid {
        recipe_id: plank_recipe_id(),
        dim: 2,
        mode: FillMode::Once.code(),
        containers: Vec::new(),
    };
    assert!(send(&u, 4, missing_cmd.clone()).await.is_err());
    assert!(send(&u, 4, missing_cmd).await.is_err());
    assert_eq!(inv(&u).await?.1, before_fail, "失败不得残留幽灵物品");

    // 崩溃重启后日志重放一致。
    let expected = inv(&u).await?.1;
    crash(u).await;
    let u = up(&dir, &id).await?;
    assert_eq!(inv(&u).await?.1, expected);
    u.auth.save_at_boundary(&dir)?;
    let disk = player_on_disk(&dir, &blocks)?;
    assert_eq!(disk.survival.inv.count(plank), expected.inv.count(plank));
    u.handle.abort();
    Ok(())
}
