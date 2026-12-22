//! 服务端的爆炸宿主：引信、连锁与冲击波由 `mw-mod-blast` 独占，规则与单机同一份，本文件只做接线。
//!
//! - 时间：每个固定步长在物理之后推进到世界毫秒时钟，与调度频率无关。
//! - 写格子：炸掉的格子按当下的方块核对后经 `land_bulk` 成批提交，随后散落合并好的掉落，都先落交接日志。
//! - 权限：服主用 [`BlastAccess`] 决定谁能摆放和点燃。波只能炸到每个点火人都有编辑权的区块，
//!   别处的方块对它炸不坏，所以隔着地界炸不到别人的东西。关掉开关时正在烧的引信一并作废。
//! - 伤害：在线玩家与敌怪按所在格的波强度各结算一次。击退只有单机有：联机的位置由客户端上报。
//! - 存档：状态域 `base_blast` 与单机同名同字节，点火人另存一域，每个维度各一份。

mod hurt;

use super::physics_view::Cells;
use crate::authority::death_scatter::{table_index, DROP_CAP};
use crate::authority::policy::BlastAccess;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use crate::authority::AuthorityGrants;
use anyhow::{anyhow, ensure, Context, Result};
use mw_mod_blast::{
    decode_v1, encode_v1, BlastRead, BlastState, Cell, ChunkCells, Exposure, Pos, Rules,
    CHARGE_BLOCK, CHARGE_LIT_BLOCK,
};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_physics::PhysicsRead;
use mw_runtime::action::ResKey;
use mw_runtime::StateStore;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockRegistry, ChunkPos, Registry, AIR, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 爆炸状态的存储域名，与单机宿主一致。
pub(super) const BLAST_DOMAIN: &str = "base_blast";
/// 点火人的存储域名：玩家编号依次排列，小端 `u64`。
const LIGHTERS_DOMAIN: &str = "base_blast_lighters";
/// 单堆件数，与掉落域一致。
const PILE: u32 = 64;

/// 按方块编号查的规则与掉落。
struct Known {
    rules: Rules,
    /// 掉落物在世界物品表里的编号。
    loot: Vec<Option<u32>>,
}

pub(super) struct BlastHost {
    state: BlastState,
    known: Option<Arc<Known>>,
    /// 还没炸完的这些炸药是谁点的，全部炸完就清空。
    lighters: BTreeSet<u64>,
    players: BTreeMap<u64, Exposure>,
    actors: BTreeMap<u64, Exposure>,
}

/// 冲击波读到的世界：地形快照、规则和点火人的编辑权。
struct Ground<'a> {
    cells: Cells<'a>,
    rules: &'a Rules,
    grants: &'a AuthorityGrants,
    lighters: &'a BTreeSet<u64>,
}

impl Ground<'_> {
    fn permitted(&self, chunk: ChunkPos) -> bool {
        let owns = |&id: &u64| self.grants.owns(PlayerId(id), chunk);
        self.lighters.iter().all(owns)
    }

    fn may_edit(&self, p: Pos) -> bool {
        let [x, y, z] = p.map(|v| v.div_euclid(CHUNK_SIZE));
        self.permitted(ChunkPos::new(x, y, z))
    }

    /// 此刻可以改动的方块；没有编辑权的区块当作读不到。
    fn block(&self, p: Pos) -> Option<BlockId> {
        self.cells.block(p).filter(|_| self.may_edit(p))
    }
}

impl BlastRead for Ground<'_> {
    fn cell(&self, p: Pos) -> Option<Cell> {
        // 没加载的答不出，引信和波会等它；别人的地界照实答“炸不坏”，不必等。
        let block = self.cells.block(p)?;
        Some(if self.may_edit(p) {
            self.rules.cell(block)
        } else {
            Cell::HARD
        })
    }

    fn chunk(&self, [x, y, z]: Pos, out: &mut ChunkCells) -> bool {
        let pos = ChunkPos::new(x, y, z);
        let Some(chunk) = self.cells.terrain.chunks.get(&pos) else {
            return false;
        };
        if !self.permitted(pos) {
            out.fill(Cell::HARD);
            return true;
        }
        for ((_, block), cell) in chunk.iter().zip(out.iter_mut()) {
            *cell = self.rules.cell(block);
        }
        true
    }
}

impl BlastHost {
    /// 读不出时从空状态开始：没炸完的部分就此停下，不拒绝开服。
    pub(super) fn open(store: &mut dyn StateStore, now_ms: u64) -> Result<Self> {
        let mut state = BlastState::at(now_ms);
        match store.read_state(BLAST_DOMAIN)?.as_deref().map(decode_v1) {
            Some(Ok(saved)) => {
                state = saved;
                state.skip_to(now_ms);
            }
            Some(Err(e)) => eprintln!("存档里的爆炸状态读不出，已跳过：{e}"),
            None => {}
        }
        let raw = store.read_state(LIGHTERS_DOMAIN)?.unwrap_or_default();
        ensure!(raw.len() % 8 == 0, "{LIGHTERS_DOMAIN}: truncated");
        let ids = raw
            .chunks_exact(8)
            .map(|b| b.try_into().map(u64::from_le_bytes));
        Ok(Self {
            state,
            known: None,
            lighters: ids.collect::<Result<_, _>>()?,
            players: BTreeMap::new(),
            actors: BTreeMap::new(),
        })
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(BLAST_DOMAIN, &encode_v1(&self.state))?;
        let ids: Vec<u8> = self.lighters.iter().flat_map(|i| i.to_le_bytes()).collect();
        store.write_state(LIGHTERS_DOMAIN, &ids)?;
        Ok(())
    }
}

/// 掉落在方块表上的换算：没有显式物品表的世界一律不掉。
fn known(st: &AuthorityState, blocks: &dyn BlockRegistry) -> Result<Known> {
    let mut plain = Registry::new();
    mw_worldgen::Palette::register(&mut plain)
        .and_then(|_| mw_sandbox::blocks::register_basic_blocks(&mut plain))
        .and_then(|_| mw_sandbox::doors::register_door_blocks(&mut plain))
        .and_then(|_| mw_sandbox::construction::register_construction_blocks(&mut plain))
        .map_err(|e| anyhow!("blast rules: {e}"))?;
    let loot = |name: &String| {
        let item = mw_sandbox::mapping::drop_for_block(st.players.registry(), name)?;
        table_index(st, &ResKey::plain(item))
    };
    Ok(Known {
        rules: Rules::new(blocks, |name| plain.lookup(name).is_some()),
        loot: st.block_names.iter().map(loot).collect(),
    })
}

impl AuthorityState {
    /// 每个固定步长推进物理，再推进爆炸。
    pub(in crate::authority) fn step_nature(&mut self) -> Result<()> {
        self.step_physics()?;
        self.step_blast()
    }

    /// 炸药的摆放与点燃：开关不许时给出原因。
    pub(in crate::authority) fn blast_denied(&self, player: PlayerId) -> Option<&'static str> {
        match self.grants.blast_access() {
            BlastAccess::Off => Some("服务器关闭了炸药"),
            BlastAccess::Admins if !self.grants.is_admin(player) => Some("只有管理员能用炸药"),
            _ => None,
        }
    }

    /// 这个方块是不是还没烧着引信的炸药。崩溃恢复后外观亮着、引信却没了的也算，可以重新点。
    pub(in crate::authority) fn unlit_charge(&self, pos: Pos, name: &str) -> bool {
        name == CHARGE_BLOCK || name == CHARGE_LIT_BLOCK && !self.wildlife.blast.state.is_lit(pos)
    }

    /// `player` 点燃这些位置上的炸药，返回新点着的个数。权限由调用方先用
    /// [`Self::blast_denied`] 核对；不是炸药、点火人无权改动或已经点着的位置忽略。
    pub(in crate::authority) fn ignite_charges(
        &mut self,
        player: PlayerId,
        sites: &[Pos],
        fuse_ms: u64,
    ) -> Result<usize> {
        let blast = &mut self.wildlife.blast;
        if blast.state.is_idle() {
            blast.lighters.clear();
        }
        blast.lighters.insert(player.0);
        self.with_ground(|state, ground| state.ignite(ground, sites, fuse_ms))
    }

    /// 信号点燃这些位置上的炸药，返回新点着的个数。开关关着时不点。
    ///
    /// 线路是谁搭的无从得知，按最严的算：只许管理员用炸药时，只炸全体管理员都能改的区块；
    /// 人人可用时，只炸全体登记玩家都能改的区块，不在线的也算。借信号炸不进别人的地界。
    pub(in crate::authority) fn ignite_by_signal(
        &mut self,
        sites: &[Pos],
        fuse_ms: u64,
    ) -> Result<usize> {
        let grants = &self.grants;
        let access = grants.blast_access();
        if access == BlastAccess::Off {
            return Ok(0);
        }
        let blast = &mut self.wildlife.blast;
        if blast.state.is_idle() {
            blast.lighters.clear();
        }
        let may = |p: &PlayerId| access == BlastAccess::Everyone || grants.is_admin(*p);
        let owners = grants.known_players().filter(may);
        blast.lighters.extend(owners.map(|p| p.0));
        self.with_ground(|state, ground| state.ignite(ground, sites, fuse_ms))
    }

    fn with_ground<T>(&mut self, f: impl FnOnce(&mut BlastState, &Ground) -> T) -> Result<T> {
        let blocks = self.physics_blocks()?;
        let known = match &self.wildlife.blast.known {
            Some(known) => known.clone(),
            None => Arc::new(known(self, &*blocks)?),
        };
        let blast = &mut self.wildlife.blast;
        blast.known = Some(known.clone());
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let ground = Ground {
            cells: Cells {
                terrain,
                blocks: &blocks,
            },
            rules: &known.rules,
            grants: &self.grants,
            lighters: &blast.lighters,
        };
        Ok(f(&mut blast.state, &ground))
    }

    /// 没有点着的炸药，也没有没传完的波。
    #[cfg(test)]
    pub(in crate::authority) fn blast_idle(&self) -> bool {
        self.wildlife.blast.state.is_idle()
    }

    /// 把爆炸推进到世界时钟：写地形、散掉落、结算伤害。
    fn step_blast(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let blast = &mut self.wildlife.blast;
        if blast.state.is_idle() || self.grants.blast_access() == BlastAccess::Off {
            if !(blast.state.is_idle() && blast.lighters.is_empty()) {
                blast.state = BlastState::at(now);
                blast.lighters.clear();
            }
            blast.state.skip_to(now);
            blast.players.clear();
            blast.actors.clear();
            return Ok(());
        }
        for blown in self.with_ground(|state, ground| state.advance(ground, now))? {
            let loot = self.wildlife.blast.known.clone().context("blast rules")?;
            let (air, spoils) = self.with_ground(|_, ground| {
                let item = |b: BlockId| loot.loot.get(b.0 as usize).copied().flatten();
                ground.rules.wreck(&blown, |p| ground.block(p), item)
            })?;
            let sets: Vec<_> = air.into_iter().map(|p| (p, AIR)).collect();
            if sets.is_empty() || !self.land_bulk(&group(&sets))? {
                continue;
            }
            for (pos, item, count) in spoils.piles(|_| PILE) {
                self.land_spoil(pos, item, count)?;
            }
        }
        self.settle_blast()
    }

    /// 散落一堆，场内掉落已满就算炸碎了。
    pub(in crate::authority) fn land_spoil(
        &mut self,
        pos: Pos,
        item: u32,
        count: u32,
    ) -> Result<()> {
        let drops = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID);
        if drops.is_some_and(|(_, s)| s.drop_count < DROP_CAP) {
            self.land_scatter(writers::BLAST, pos, (item, count))?;
        }
        Ok(())
    }
}
