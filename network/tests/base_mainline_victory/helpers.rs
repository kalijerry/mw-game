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
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog)?;
    Ok(catalog.build()?.0)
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
