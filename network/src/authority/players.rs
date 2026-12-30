//! 权威玩家表：每名玩家的背包与位姿由服务端独占，客户端只能经命令改变。
//!
//! 状态放在宿主（模拟线程）里，写入走 `mw-mod-player` 的 `check` / `apply` / `commit`，
//! 持久化走 `mw-player-store` 的分片。首次登录建新玩家，已登记分片损坏则拒绝该玩家。

use anyhow::{anyhow, Result};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_player::{
    commit, Intent, Mode, Op, PlayerCore, PlayerDomain, PlayerStage, PlayersState, Pose, Respawn,
};
use mw_player_store::{Mode as StoreMode, PlayerState, Respawn as StoreRespawn};
use mw_runtime::{Domain, ResKey};
use mw_session::PlayerId;
use std::collections::BTreeMap;
use std::sync::Arc;
mod give;
use give::from_store;

/// 分片里本域暂不接管的字段，原样搬运。
#[derive(Clone, Debug, Default)]
struct Carry {
    health: u32,
    air_ms: u32,
    diet: Vec<u8>,
    /// 读入分片的修订。本进程的修订在其上累加，保证存盘修订不倒退。
    base_rev: u64,
    /// 读入分片记录的日志修订（不含未进交接日志的统计/进度脏标）。
    base_journal_rev: u64,
    /// 所在维度标识；空串读作主维度。
    dimension: String,
    /// 各维度的上次离开位置，随分片存盘。
    at: BTreeMap<String, [f64; 3]>,
    /// 换维等进交接日志但不经过玩家域差量的变化次数，计入 `stable_rev` 与分片修订。
    extra_rev: u64,
    /// 跨维个人绑定储物箱 27 格库存，与玩家分片同批持久化。
    bound_chest: mw_items::BoundChest,
    /// 个人绑定储物箱当前会话内的内容修订，供容器查询与 `expect_rev` 对齐。
    bound_chest_rev: u64,
    /// 仅用于触发分片落盘的统计/进度脏标，绝不计入 `stable_rev`。
    pub(in crate::authority) ledger_rev: u64,
    /// 玩家行为统计确定性整数账本。
    pub(in crate::authority) stats: mw_packs::quests::PlayerStats,
    /// 玩家进度里程碑账本。
    pub(in crate::authority) advancements: mw_packs::quests::AdvProgress,
    /// 上一次累计游玩时长的世界毫秒。
    pub(in crate::authority) last_play_ms: Option<u64>,
    /// 上一次因游玩时长递增修订的世界毫秒。
    pub(in crate::authority) last_play_flushed_ms: u64,
}

/// 全体在场玩家。
pub(super) struct Players {
    pub(super) state: PlayersState,
    pub(super) reg: Arc<ItemRegistry>,
    /// 合成格用的配方表，与 `state` 里的是同一份；单次操作的玩家副本据此核对取成品。
    pub(super) recipes: Arc<RecipeRegistry>,
    carry: BTreeMap<u64, Carry>,
    /// 已落盘的本进程修订，与当前修订不同即为脏。
    saved: BTreeMap<u64, u64>,
    default_mode: Mode,
}

impl Players {
    pub(super) fn new(reg: Arc<ItemRegistry>, recipes: Arc<RecipeRegistry>) -> Self {
        let mut state = PlayersState::new(reg.clone());
        state.set_recipes(recipes.clone());
        Self {
            state,
            reg,
            recipes,
            carry: BTreeMap::new(),
            saved: BTreeMap::new(),
            default_mode: Mode::Survival,
        }
    }

    pub(super) fn for_world(
        reg: Arc<ItemRegistry>,
        recipes: Arc<RecipeRegistry>,
        records: &BTreeMap<String, String>,
    ) -> Self {
        let mut players = Self::new(reg, recipes);
        if let Some(raw) = records.get(mw_cheats::WORLD_OPTIONS_META_KEY) {
            if let Ok(opts) = mw_cheats::WorldOptions::decode_text(raw) {
                players.default_mode = if opts.hardcore {
                    Mode::Survival
                } else {
                    match opts.initial_mode {
                        mw_cheats::GameMode::Survival => Mode::Survival,
                        mw_cheats::GameMode::Creative => Mode::Creative,
                        mw_cheats::GameMode::Adventure => Mode::Adventure,
                        mw_cheats::GameMode::Spectator => Mode::Spectator,
                    }
                };
                return players;
            }
        }
        if let Some(raw) = records.get(super::new_world::GAMEMODE_KEY) {
            players.default_mode = match raw.as_str() {
                "creative" => Mode::Creative,
                "adventure" => Mode::Adventure,
                "spectator" => Mode::Spectator,
                _ => Mode::Survival,
            };
        }
        players
    }

    pub(super) fn registry(&self) -> &ItemRegistry {
        self.state.registry()
    }

    pub(super) fn is_present(&self, player: PlayerId) -> bool {
        self.state.core(player.0).is_some()
    }

    pub(super) fn core(&self, player: PlayerId) -> Option<&PlayerCore> {
        self.state.core(player.0)
    }

    pub(super) fn rev(&self, player: PlayerId) -> u64 {
        self.state.rev(player.0)
    }

    /// 当前背包第 `slot` 格里的物品内容。
    pub(super) fn held_in(&self, player: PlayerId, slot: u16) -> Option<mw_vault_host::Carried> {
        let core = self.state.core(player.0)?;
        let stack = core.active().inv.get(usize::from(slot))?;
        Some(mw_vault_host::Carried::of(self.registry(), stack))
    }

    /// 玩家入场：用已存分片或新建的状态。已在场则不变。
    pub(super) fn admit(
        &mut self,
        player: PlayerId,
        stored: Option<PlayerState>,
        spawn: [f64; 3],
        now_ms: u64,
    ) {
        if self.is_present(player) {
            return;
        }
        let (core, carry) = match stored {
            Some(s) => from_store(s),
            None => {
                let mut core = PlayerCore::new(Pose {
                    pos: spawn,
                    yaw: 0.0,
                    pitch: 0.0,
                });
                core.mode = self.default_mode;
                (
                    core,
                    Carry {
                        health: 20,
                        air_ms: 10_000,
                        dimension: mw_player_store::MAIN_DIMENSION.to_owned(),
                        ..Carry::default()
                    },
                )
            }
        };
        let fresh = carry.base_rev == 0;
        self.carry.insert(player.0, carry);
        let rev = self.state.insert(player.0, core, now_ms);
        // 新玩家需要一次首存；读自分片的玩家入场时不算脏。
        self.saved.insert(player.0, if fresh { 0 } else { rev });
    }

    /// 核对并算出一个操作的暂存差量，不改状态。拒绝时返回错误。
    pub(super) fn plan(
        &self,
        player: PlayerId,
        op: Op,
        expect_rev: Option<u64>,
    ) -> Result<PlayerStage> {
        let intent = Intent {
            player: player.0,
            expect_rev,
            op,
        };
        let checked =
            PlayerDomain::check(&self.state, &intent).map_err(|r| anyhow!("rejected: {r:?}"))?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(&self.state, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("rejected: {r:?}"))?;
        Ok(stage)
    }

    /// 几步背包操作记进同一份差量，任何一步做不成整份作废。
    pub(super) fn plan_all(&self, player: PlayerId, ops: Vec<Op>) -> Result<PlayerStage> {
        let mut stage = PlayerStage::default();
        for op in ops {
            // 只在叠加了前几步的差量上做：只看原背包的预检会把“先扣后给”判成放不下。
            let plan = mw_mod_player::Plan {
                player: player.0,
                op,
            };
            PlayerDomain::apply(&self.state, &mut stage, &plan)
                .map_err(|r| anyhow!("rejected: {r:?}"))?;
        }
        Ok(stage)
    }

    /// 提交已核对的差量（不可失败），返回该玩家的新修订。
    pub(super) fn commit_player(
        &mut self,
        player: PlayerId,
        stage: PlayerStage,
        now_ms: u64,
    ) -> u64 {
        commit(&mut self.state, stage, now_ms);
        self.state.rev(player.0)
    }

    /// 跨重启稳定的修订：仅含入账交接日志的玩家域与换维修订，不受统计/进度脏标影响。
    pub(super) fn stable_rev(&self, player: PlayerId) -> u64 {
        let (base, extra) = self
            .carry
            .get(&player.0)
            .map_or((1, 0), |c| (c.base_journal_rev.max(1), c.extra_rev));
        base + self.state.rev(player.0).saturating_sub(1) + extra
    }

    /// 脏判定用的标记：玩家域修订、换维次数与统计/进度脏标之和。
    fn mark(&self, id: u64) -> u64 {
        self.state.rev(id).saturating_add(
            self.carry
                .get(&id)
                .map_or(0, |c| c.extra_rev.saturating_add(c.ledger_rev)),
        )
    }

    /// 落盘前或测试读取玩家个人绑定储物箱。
    pub(in crate::authority) fn bound_chest(
        &self,
        player: PlayerId,
    ) -> Option<&mw_items::BoundChest> {
        Some(&self.carry.get(&player.0)?.bound_chest)
    }

    /// 个人绑定储物箱在当前会话内的内容修订。
    pub(in crate::authority) fn bound_chest_rev(&self, player: PlayerId) -> u64 {
        self.carry.get(&player.0).map_or(0, |c| c.bound_chest_rev)
    }

    /// 替换玩家个人绑定储物箱并推进脏标记修订。
    pub(in crate::authority) fn set_bound_chest(
        &mut self,
        player: PlayerId,
        next: mw_items::BoundChest,
    ) -> u64 {
        if let Some(carry) = self.carry.get_mut(&player.0) {
            carry.bound_chest = next;
            carry.extra_rev = carry.extra_rev.saturating_add(1);
            carry.bound_chest_rev = carry.bound_chest_rev.saturating_add(1);
            return carry.bound_chest_rev;
        }
        0
    }

    /// 发放物品的差量，不改状态。
    #[cfg(test)]
    pub(super) fn plan_give(
        &self,
        player: PlayerId,
        item: &str,
        count: u32,
    ) -> Result<PlayerStage> {
        self.plan_give_with(player, item, count, None)
    }
    /// 可带编好的铭刻数据。
    pub(super) fn plan_give_with(
        &self,
        player: PlayerId,
        item: &str,
        count: u32,
        ench: Option<&[u8]>,
    ) -> Result<PlayerStage> {
        let key = super::cmd_names::item_key(self.state.registry(), item)?;
        let data = super::command_enchant::given(self.state.registry(), &key, ench)?;
        let op = Op::Give {
            key: ResKey { item: key, data },
            count,
        };
        self.plan(player, op, None)
    }
}

mod dims;
mod stats;
#[cfg(test)]
mod tests;
