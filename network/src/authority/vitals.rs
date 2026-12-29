//! 权威体征表：每名在场玩家的生命、氧气与死亡序号由服务端独占，写入只经 `mw-mod-vitals`
//! 的 `check` / `apply` / `commit`，经 `mw_actions::life::run_life` 编排。
//!
//! 修订与玩家表一样跨重启稳定：`稳定修订 = 分片修订 + 本进程修订 - 1`，交接日志用它判断
//! “已含 / 未含”。日志里体征域名为 [`JOURNAL_DOMAIN`]（不是世界里的 `base:vitals`：体征由宿主独占，
//! 不挂世界系统），暂存字节是 [`VitalsStage`] 的编码，后接这次提交附带的死亡通知，
//! 重放时一并还原，所以崩溃前后 `MWO1` 查到的通知相同。
//! 持久化见 `vitals_io`。体征域没有分片的玩家按新玩家默认，分片损坏则拒绝开服。

use super::death_query::{DeathNotice, DEATH_NOTICE_LEN};
use super::handoff_hook::Part;
use anyhow::{anyhow, ensure, Result};
use mw_coord::Coord;
use mw_mod_vitals::{commit, DamageSource, VitalsConfig, VitalsRec, VitalsStage, VitalsState};
use mw_runtime::action::Stage;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 交接日志里的体征域名。
pub(super) const JOURNAL_DOMAIN: &str = "authority-vitals";
/// 每名玩家最多保留的近期受击同步记录条数（不落盘）。
const MAX_RECENT_HURTS: usize = 4;

/// 服务端确认生效的一次玩家受击记录（瞬态，经 `MWO1` 状态文本下发）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlayerHurtSync {
    pub(super) seq: u64,
    pub(super) source: DamageSource,
    pub(super) amount: u32,
    pub(super) knockback_mm_s: [i32; 3],
    pub(super) from_mm: Option<[Coord; 3]>,
}

/// 启动时读入、尚未有人入场的体征分片。
pub(super) struct Shard {
    pub(super) rec: VitalsRec,
    /// 分片里的稳定修订。
    pub(super) rev: u64,
    pub(super) notice: Option<DeathNotice>,
}

/// 体征状态表加稳定修订、死亡通知与落盘登记。
pub(super) struct VitalsHost {
    pub(super) state: VitalsState,
    /// 读入分片的修订；新玩家为 1。
    base: BTreeMap<u64, u64>,
    notices: BTreeMap<u64, DeathNotice>,
    /// 已落盘时的本进程修订，与当前不同即为脏。
    pub(super) saved: BTreeMap<u64, u64>,
    pub(super) stored: BTreeMap<u64, Shard>,
    /// 盘上已有分片的玩家，索引域据此写出。
    pub(super) indexed: BTreeSet<u64>,
    /// 戴着谐盾护符的玩家的护盾；不落盘。
    pub(super) shields: BTreeMap<u64, mw_packs::ShieldCharm>,
    /// 戴着滋养护符的玩家的进食冷却；不落盘。
    pub(super) nourish: BTreeMap<u64, mw_packs::NourishCharm>,
    /// 每名玩家单调递增的受击同步序号（从 1 起）；不落盘。
    hurt_seq: BTreeMap<u64, u64>,
    /// 每名玩家近期已生效的受击记录（最多 4 条，按由旧到新排）；不落盘，重生或下线清空。
    recent_hurts: BTreeMap<u64, VecDeque<PlayerHurtSync>>,
    /// 每名玩家生效中的定时状态效果；不落盘。
    pub(super) effects: BTreeMap<u64, mw_mod_vitals::StatusEffects>,
}

impl Default for VitalsHost {
    fn default() -> Self {
        Self::new(BTreeMap::new())
    }
}

impl VitalsHost {
    /// 以启动时读到的分片构造。
    pub(super) fn new(stored: BTreeMap<u64, Shard>) -> Self {
        Self {
            state: VitalsState::new(VitalsConfig::default()),
            base: BTreeMap::new(),
            notices: BTreeMap::new(),
            saved: BTreeMap::new(),
            indexed: stored.keys().copied().collect(),
            stored,
            shields: BTreeMap::new(),
            nourish: BTreeMap::new(),
            hurt_seq: BTreeMap::new(),
            recent_hurts: BTreeMap::new(),
            effects: BTreeMap::new(),
        }
    }

    /// 玩家入场：用已存分片，没有记录才建满生命的新记录。已在场则不变。
    pub(super) fn admit(&mut self, player: u64, now_ms: u64) {
        if self.state.rec(player).is_some() {
            return;
        }
        let (rec, base, notice) = match self.stored.remove(&player) {
            Some(s) => (s.rec, s.rev.max(1), s.notice),
            None => (VitalsRec::fresh(self.state.config()), 1, None),
        };
        let rev = self.state.insert(player, rec, now_ms);
        self.base.insert(player, base);
        self.saved.insert(player, rev);
        match notice {
            Some(n) => self.notices.insert(player, n),
            None => self.notices.remove(&player),
        };
    }

    pub(super) fn rec(&self, player: u64) -> Option<&VitalsRec> {
        self.state.rec(player)
    }

    /// 读取玩家当前累计的冻伤毫秒数（不存在返回 `0`）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn freeze_ms(&self, player: u64) -> u32 {
        self.state.rec(player).map_or(0, |r| r.snap.freeze_ms)
    }

    /// 读取玩家当前冻伤计量槽千分比（`0..=1000`）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn freeze_permille(&self, player: u64) -> u32 {
        let full = self.state.config().freeze_full_ms;
        if full == 0 {
            return 0;
        }
        let ms = self.freeze_ms(player);
        (u64::from(ms) * 1_000 / u64::from(full)).min(1_000) as u32
    }

    /// 跨重启稳定的修订，新玩家为 1。
    pub(super) fn stable_rev(&self, player: u64) -> u64 {
        let base = self.base.get(&player).copied().unwrap_or(1);
        base + self.state.rev(player).saturating_sub(1)
    }

    /// 最近一次已办完的死亡通知。
    pub(super) fn notice(&self, player: u64) -> Option<DeathNotice> {
        self.notices.get(&player).copied()
    }

    /// 记下服务端确认生效的一次玩家受击，返回分配的递增序号（从 1 起）。
    pub(super) fn record_hurt(
        &mut self,
        player: u64,
        source: DamageSource,
        amount: u32,
        knockback_mm_s: [i32; 3],
        from_mm: Option<[Coord; 3]>,
    ) -> u64 {
        let seq = self.hurt_seq.entry(player).or_insert(0);
        *seq = seq.saturating_add(1);
        let assigned = *seq;
        let ring = self.recent_hurts.entry(player).or_default();
        if ring.len() == MAX_RECENT_HURTS {
            ring.pop_front();
        }
        ring.push_back(PlayerHurtSync {
            seq: assigned,
            source,
            amount,
            knockback_mm_s,
            from_mm,
        });
        assigned
    }

    /// 按由旧到新顺序读取玩家近期尚未清空的受击记录。
    pub(super) fn recent_hurts(&self, player: u64) -> impl Iterator<Item = &PlayerHurtSync> {
        self.recent_hurts
            .get(&player)
            .into_iter()
            .flat_map(|q| q.iter())
    }

    /// 清空玩家暂存的受击记录（重生或下线时调用）；序号保持单调不回绕。
    pub(super) fn clear_hurts(&mut self, player: u64) {
        self.recent_hurts.remove(&player);
    }

    /// 提交已核对的差量（不可失败），可附一条死亡通知。
    pub(super) fn commit(
        &mut self,
        player: u64,
        stage: VitalsStage,
        notice: Option<DeathNotice>,
        now_ms: u64,
    ) {
        commit(&mut self.state, stage, now_ms);
        if let Some(n) = notice {
            self.notices.insert(player, n);
        }
    }

    /// 差量对应的日志部分。
    pub(super) fn part(
        &self,
        player: u64,
        stage: &VitalsStage,
        notice: Option<DeathNotice>,
    ) -> Part {
        let pre = self.stable_rev(player);
        let bytes = Stage::encode(stage);
        let mut out = (bytes.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&bytes);
        match notice {
            Some(n) => {
                out.push(1);
                out.extend_from_slice(&n.encode());
            }
            None => out.push(0),
        }
        Part {
            name: JOURNAL_DOMAIN.to_owned(),
            pre,
            post: pre + 1,
            stage: out,
        }
    }

    /// 重放：解开日志里的体征部分并提交。
    pub(super) fn redo(&mut self, player: u64, bytes: &[u8], now_ms: u64) -> Result<()> {
        let (head, rest) = bytes
            .split_at_checked(4)
            .ok_or_else(|| anyhow!("vitals stage too short"))?;
        let len = u32::from_le_bytes(head.try_into()?) as usize;
        ensure!(rest.len() > len, "vitals stage truncated");
        let (stage, tail) = rest.split_at(len);
        let stage = <VitalsStage as Stage>::decode(stage).map_err(|e| anyhow!("vitals: {e}"))?;
        ensure!(
            stage.players().all(|p| p == player),
            "vitals stage names another player"
        );
        let notice = match tail {
            [0] => None,
            [1, raw @ ..] if raw.len() == DEATH_NOTICE_LEN => Some(DeathNotice::decode(raw)?),
            _ => anyhow::bail!("vitals stage tail"),
        };
        self.commit(player, stage, notice, now_ms);
        Ok(())
    }
}
