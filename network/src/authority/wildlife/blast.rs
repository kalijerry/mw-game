//! 服务端的爆炸宿主：引信、连锁与冲击波由 `mw-mod-blast` 独占，规则与单机同一份，本文件只做接线。
//!
//! - 归属：每个点火人的炸药各成一份 [`BlastState`]，经信号点燃的另成一份，互不合并也互不熄火。
//! - 时间：每个固定步长在物理之后推进到世界毫秒时钟。一步里至多 [`BUSY_PER_STEP`] 份真的在炸，
//!   更多的轮流来，轮空的整份顺延，许多人同时起爆也不会拖慢一步。
//! - 写格子：炸掉的格子按当下的方块核对后经 `land_bulk` 成批提交，随后散落合并好的掉落，都先落交接日志。
//!   崩在两者之间时少掉几堆掉落，不会多出来。
//! - 权限：服主用 [`BlastAccess`] 决定谁能摆放和点燃，不再有资格的人正在烧的引信一并熄灭。
//!   波只炸得动点火人有编辑权的区块，见 `blast/ground.rs`。
//! - 伤害与击退：见 `blast/hurt.rs`（与单机同一套公式与护甲击退抗性，复用现有 `hurt` 同步行与位移预算宽限下发）。
//! - 存档：见 `blast/save.rs`，每个维度各一份。崩溃后地形由日志补到存档点之后，
//!   没传完的波就此停下，没起爆的炸药照常烧，见 [`AuthorityState::settle_blast_after_replay`]。

pub(super) mod fuses;
mod ground;
mod hurt;
pub(super) mod save;
mod speed;

use super::physics_view::Cells;
use crate::authority::death_scatter::DROP_CAP;
use crate::authority::policy::BlastAccess;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{Context, Result};
pub(super) use ground::Known;
use ground::{known, Ground, Permits};
use mw_mod_blast::{BlastState, Exposure, Pos, CHARGE_BLOCK, CHARGE_LIT_BLOCK};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_voxel_sim::PhysicsRead as _;
use mw_session::PlayerId;
use mw_world::BlockRegistry as _;
use mw_world::{BlockId, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;
mod step_blast;

/// 单堆件数，与掉落域一致。
const PILE: u32 = 64;
/// 一步里至多几份爆炸同时推进。
const BUSY_PER_STEP: usize = 2;
/// 信号点燃的要逐个核对登记玩家，查过的区块隔这么久才重查，游戏毫秒。
const SIGNAL_RECHECK_MS: u64 = 1000;

/// 一份爆炸算谁的。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Owner {
    /// 这名玩家亲手点的。
    Player(PlayerId),
    /// 信号电路点的，线路是谁搭的、谁触发的无从得知。
    Signal,
}

/// 一个点火人还没炸完的那些炸药。
#[derive(Default)]
struct Group {
    state: BlastState,
    permits: Permits,
    players: BTreeMap<u64, Exposure>,
    actors: BTreeMap<u64, Exposure>,
}

#[derive(Default)]
pub(super) struct BlastHost {
    groups: BTreeMap<Owner, Group>,
    known: Option<Arc<Known>>,
    /// `/tntspeed` 设的连锁速度；没设过用规则自带的。
    speed: Option<u16>,
}

impl BlastHost {
    fn is_lit(&self, pos: Pos) -> bool {
        self.groups.values().any(|g| g.state.is_lit(pos))
    }
}

impl AuthorityState {
    /// 每个固定步长依次推进物理、爆炸和工程单位。
    pub(in crate::authority) fn step_nature(&mut self) -> Result<()> {
        self.step_physics()?;
        self.step_blast()?;
        self.step_crews()?;
        self.step_falls()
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
        name == CHARGE_BLOCK || name == CHARGE_LIT_BLOCK && !self.wildlife.blast.is_lit(pos)
    }

    /// `player` 点燃这些位置上的炸药，返回新点着的个数。权限由调用方先用
    /// [`Self::blast_denied`] 核对；不是炸药、点火人无权改动或已经点着的位置忽略。
    pub(in crate::authority) fn ignite_charges(
        &mut self,
        player: PlayerId,
        sites: &[Pos],
        fuse_ms: u64,
    ) -> Result<usize> {
        self.ignite(Owner::Player(player), sites, fuse_ms)
    }

    /// 信号点燃这些位置上的炸药，返回新点着的个数。
    ///
    /// 拨拉杆、踩压力板谁都能做，所以只在人人可用时才点；
    /// 只炸全体登记玩家都能改的区块，不在线的也算，借信号炸不进别人的地界。
    pub(in crate::authority) fn ignite_by_signal(
        &mut self,
        sites: &[Pos],
        fuse_ms: u64,
    ) -> Result<usize> {
        if self.grants.blast_access() != BlastAccess::Everyone {
            return Ok(0);
        }
        self.ignite(Owner::Signal, sites, fuse_ms)
    }

    /// 炸药矿车触发的单点起爆：复用与信号点火相同的权限与冲击波结算通道。
    pub(in crate::authority) fn detonate_cart_blast(&mut self, pos: Pos) -> Result<bool> {
        if self.grants.blast_access() != BlastAccess::Everyone {
            return Ok(false);
        }
        let now = self.world.now_ms();
        let speed = self.wildlife.blast.speed;
        self.wildlife
            .blast
            .groups
            .entry(Owner::Signal)
            .or_insert_with(|| speed::fresh(now, speed));
        let ok = self.with_ground(Owner::Signal, |state, ground| {
            state.detonate_at(ground, pos)
        })?;
        self.wildlife.blast.groups.retain(|_, g| !g.state.is_idle());
        Ok(ok)
    }

    fn ignite(&mut self, owner: Owner, sites: &[Pos], fuse_ms: u64) -> Result<usize> {
        let now = self.world.now_ms();
        let blast = &mut self.wildlife.blast;
        let unlit = |p: &Pos| !blast.is_lit(*p);
        let sites: Vec<Pos> = sites.iter().copied().filter(unlit).collect();
        let speed = blast.speed;
        let group = blast.groups.entry(owner);
        group.or_insert_with(|| speed::fresh(now, speed));
        let lit = self.with_ground(owner, |state, ground| state.ignite(ground, &sites, fuse_ms))?;
        let blast = &mut self.wildlife.blast;
        blast.groups.retain(|_, g| !g.state.is_idle());
        Ok(lit)
    }

    /// 按方块编号查的规则，首次用到时建；工程单位也按它分辨地形、建材与设备。
    pub(super) fn blast_known(&mut self) -> Result<Arc<Known>> {
        if let Some(known) = &self.wildlife.blast.known {
            return Ok(known.clone());
        }
        let blocks = self.physics_blocks()?;
        let built = Arc::new(known(self, &*blocks)?);
        Ok(self.wildlife.blast.known.insert(built).clone())
    }

    fn with_ground<T>(
        &mut self,
        owner: Owner,
        f: impl FnOnce(&mut BlastState, &Ground) -> T,
    ) -> Result<T> {
        let blocks = self.physics_blocks()?;
        let known = self.blast_known()?;
        let blast = &mut self.dim.wildlife.blast;
        let group = blast.groups.get_mut(&owner).context("blast group")?;
        let (_, terrain) = self
            .dim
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
            owner,
            permits: &group.permits,
        };
        Ok(f(&mut group.state, &ground))
    }

    /// 没有点着的炸药，也没有没传完的波。
    #[cfg(test)]
    pub(in crate::authority) fn blast_idle(&self) -> bool {
        self.wildlife.blast.groups.is_empty()
    }

    /// 重放交接日志之后调用：地形已经比存档点的爆炸状态新，没传完的波不再接着传。
    pub(in crate::authority) fn settle_blast_after_replay(&mut self) {
        let groups = self.wildlife.blast.groups.values_mut();
        groups.for_each(|g| g.state.drop_wave());
    }
}
