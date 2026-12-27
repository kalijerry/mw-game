//! `base_mainline_victory` 测试辅助：基础物品表、区块邻域、房主区域授权与方块表构建。

use anyhow::Result;
use mw_coord::Coord;
use mw_network::authority::{AuthorityGrants, CommandPerm, OWNER};
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

pub const TICKET: [u8; 32] = [88; 32];

pub fn block_reg(meta: &mw_save::WorldMeta) -> mw_world::Registry {
    let mut reg = mw_world::Registry::new();
    for name in meta.names.names() {
        if mw_world::BlockRegistry::lookup(&reg, name).is_none() {
            let _ = reg.register(mw_world::BlockDef::solid(name, 1));
        }
    }
    reg
}

pub fn read_ledger_at(dir: &std::path::Path) -> Result<mw_mainline::MainlineLedger> {
    use anyhow::Context;
    let meta = mw_save::read_world_meta(dir)?;
    let mut store = mw_save::DirStore::open_readonly(dir, &block_reg(&meta))?;
    let bytes = mw_save::StateStore::read_state(&mut store, mw_mainline::MAINLINE_SAVE_DOMAIN)?
        .context("missing authority-mainline domain")?;
    mw_mainline::decode_ledger(&bytes).map_err(|e| anyhow::anyhow!("{e}"))
}

pub fn base_items() -> Result<mw_items::ItemRegistry> {
    Ok(mw_sandbox::builtin()?.0)
}

pub fn chunks_around(pos: [Coord; 3], r: Coord) -> Vec<ChunkPos> {
    let c = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    (-r..=r)
        .flat_map(|dz| {
            (-r..=r).flat_map(move |dx| {
                (-1..=1).map(move |dy| ChunkPos::new(c.x + dx, c.y + dy, c.z + dz))
            })
        })
        .collect()
}

pub fn make_grants(spawn: [Coord; 3]) -> Result<AuthorityGrants> {
    let initial: BTreeSet<ChunkPos> = chunks_around(spawn, 1).into_iter().collect();
    let mut grants = AuthorityGrants::for_owner(&TICKET, "tester", initial)?;
    grants.set_host(OWNER, true);
    grants.track_position(
        OWNER,
        [
            spawn[0] as f64 + 0.5,
            spawn[1] as f64,
            spawn[2] as f64 + 0.5,
        ],
    );
    grants.grant_commands(
        OWNER,
        [
            CommandPerm::Give,
            CommandPerm::Tp,
            CommandPerm::SetBlock,
            CommandPerm::Creative,
        ],
    );
    Ok(grants)
}

/// 只认首击时锁定的同一只首领。读取最新视图，不额外推进游戏时间。
pub async fn warden_position(rig: &super::Rig, id: u64) -> Result<[Coord; 3]> {
    use anyhow::Context;
    use mw_mainline::{ENTITY_SANCTUM_WARDEN, VOID_ARENA_CENTER};
    use mw_network::authority::WildlifeClient;

    let mut view = WildlifeClient::default();
    let chunks = chunks_around(VOID_ARENA_CENTER, 1);
    rig.client
        .fetch_wildlife(mw_network::Mode::Tcp, &mut view, &chunks)
        .await?;
    view.view()
        .context("圣所实体视图未就绪")?
        .actors
        .into_iter()
        .find(|a| a.id == id && a.kind == ENTITY_SANCTUM_WARDEN)
        .map(|a| a.pos_mm)
        .context("圣所内找不到原首领")
}

pub async fn repeat_shards(rig: &super::Rig, base: [Coord; 3], fortress: [Coord; 3]) -> Result<()> {
    use super::{CINDER_RIFT_DIM, ENTITY_RIFT_SENTINEL, ITEM_CRYSTAL_SWORD};
    use anyhow::Context;

    assert_eq!(rig.count_item("echo_shard").await?, 2);
    rig.use_block([base[0] + 1, base[1] + 1, base[2]], 2)
        .await?;
    rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), CINDER_RIFT_DIM);
    rig.select_item(ITEM_CRYSTAL_SWORD).await?;
    rig.srv("/heal").await?;
    rig.tp(fortress).await?;
    // 首战后其余守卫会巡逻，按当前坐标接近，不能把出生点当作命中位置。
    for expected in [3, 4] {
        let guard = rig.find_actor(fortress, ENTITY_RIFT_SENTINEL).await?;
        let [x, y, z] = guard.pos_mm.map(|v| v.div_euclid(1_000));
        rig.tp([x + 4, y, z]).await?;
        for hit in 1..=4 {
            rig.srv("/heal").await?;
            rig.attack(guard.id)
                .await
                .with_context(|| format!("第 {expected} 片，第 {hit} 击"))?;
            rig.tick(9)?;
        }
        assert_eq!(rig.count_item("echo_shard").await?, expected);
    }
    rig.tp([2, 41, 0]).await?;
    rig.use_block([4, 41, 0], 2).await?;
    rig.join().await?;
    Ok(())
}
