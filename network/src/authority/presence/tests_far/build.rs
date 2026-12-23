//! 远处挖一格、放一格和够箱子的距离，和原点一样。
use super::places;
use super::rig::{site, ticket, Site, ME, STONE};
use crate::authority::command::AuthorityCommand;
use crate::authority::exec::execute_command;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::dimension::DimScope;
use anyhow::Result;
use mw_mod_player::Mode;
use mw_session::OpId;
use mw_world::{BlockId, BlockPos, Coord, AIR};

fn block(site: &Site, local: [i32; 3]) -> BlockId {
    let [x, y, z] = site.cell(local);
    let p = BlockPos::new(x, y, z);
    let snap = site.st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
    snap.unwrap().1.chunks[&p.chunk()].get(p.local())
}

pub(super) fn run(site: &mut Site, op: u64, cmd: &AuthorityCommand) -> bool {
    let scope = DimScope::main();
    let raw = cmd.encode().unwrap();
    let target = cmd.chunk_pos();
    let mine = ticket(ME);
    execute_command(&mut site.st, &mine, OpId(op), &scope, &raw, cmd, target).is_ok()
}

pub(super) fn enlist(site: &mut Site, mode: Mode) {
    let mut core = mw_mod_player::PlayerCore::new(mw_mod_player::Pose {
        pos: site.world([1.5, 1.0, 1.5]),
        yaw: 0.,
        pitch: 0.,
    });
    core.mode = mode;
    site.st.players.state.insert(ME.0, core, 0);
}

/// 放一格石头、放一格够不着的、在另一处再放一格。返回每条命令成没成和三格现在的方块。
fn place(at: Coord) -> Result<(Vec<bool>, Vec<BlockId>)> {
    let mut site = site(at, &[])?;
    enlist(&mut site, Mode::Creative);
    site.join(ME)?;
    site.st.players.give(ME, "stone", 8, 0)?;
    let cells = [[3, 1, 1], [9, 1, 1], [1, 1, 4]];
    let done = cells
        .iter()
        .zip(1..)
        .map(|(&c, op)| {
            let cmd = AuthorityCommand::PlaceBlock {
                pos: site.cell(c),
                block: "base:stone".into(),
            };
            run(&mut site, op, &cmd)
        })
        .collect();
    Ok((done, cells.iter().map(|&c| block(&site, c)).collect()))
}

#[test]
fn placing_blocks_matches_the_origin() -> Result<()> {
    // 眼在本地 (1.5, 2.62, 1.5)：第二格相距超过五格，放不上。
    let expected = (vec![true, false, true], vec![STONE, AIR, STONE]);
    for at in places() {
        assert_eq!(place(at)?, expected, "区块 {at}");
    }
    Ok(())
}

/// 挖脚边的一格地面和一格够不着的。
fn dig(at: Coord) -> Result<(Vec<bool>, Vec<BlockId>)> {
    let mut site = site(at, &[])?;
    enlist(&mut site, Mode::Creative);
    site.join(ME)?;
    let cells = [[3, 0, 1], [10, 0, 1]];
    let done = cells
        .iter()
        .zip(1..)
        .map(|(&c, op)| {
            let cmd = AuthorityCommand::Break {
                pos: site.cell(c),
                face: 2,
                expect_chunk_rev: 0,
            };
            run(&mut site, op, &cmd)
        })
        .collect();
    Ok((done, cells.iter().map(|&c| block(&site, c)).collect()))
}

#[test]
fn digging_blocks_matches_the_origin() -> Result<()> {
    let expected = (vec![true, false], vec![AIR, STONE]);
    for at in places() {
        assert_eq!(dig(at)?, expected, "区块 {at}");
    }
    Ok(())
}

#[test]
fn chest_reach_matches_the_origin() -> Result<()> {
    for at in places() {
        // x = 3 的两格墙后面那一格看不到。
        let mut site = site(at, &[[2, 1, 1], [3, 1, 1], [3, 2, 1]])?;
        site.join(ME)?;
        let reach = |c| crate::authority::factory_query::in_reach(&site.st, ME, site.cell(c));
        assert!(reach([2, 1, 1]), "区块 {at}");
        assert!(!reach([4, 1, 1]), "区块 {at}");
        assert!(!reach([12, 0, 1]), "区块 {at}");
    }
    Ok(())
}
