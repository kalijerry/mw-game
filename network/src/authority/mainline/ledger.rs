//! `authority-mainline` 账本持久化、版本化编解码与崩溃重放适配。
//!
//! 存档域 `authority-mainline` 直接保存 `mw_mainline::encode_ledger` 的严格版本 1 JSON；
//! 单调修订号单独存在 `authority-mainline-rev` 供交接日志幂等核对。

use crate::authority::combat::MobHit;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mainline::{
    decode_ledger, encode_ledger, sanctum_anchor, MainlineHudSnapshot, MainlineLedger,
    MainlineVictorySummary, WardenState, MAINLINE_SAVE_DOMAIN, PORTAL_COOLDOWN_MS,
};
use mw_save::StateStore;
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeMap;

/// 存档域名与交接日志域名（严格为 `"authority-mainline"`）。
pub(in crate::authority) const DOMAIN: &str = MAINLINE_SAVE_DOMAIN;
/// 交接日志核对用的单调修订号与时钟辅助域（16 字节 `[rev, clock]` 小端 `u64`，兼容旧 8 字节）。
const REV_DOMAIN: &str = "authority-mainline-rev";

/// 权威服务端持有的底座主线状态（挂在主状态上，不随额外维度切换而换出）。
pub(in crate::authority) struct MainlineHost {
    /// 交接日志单调修订号。
    pub(super) rev: u64,
    /// 持久化四幕主线账本。
    pub(super) ledger: MainlineLedger,
    /// 主世界种子（用于确定性派生圣所锚点）。
    pub(super) seed: i64,
    /// 本次开服前已走过的主线时间偏移（世界时钟每次重启从零计）。
    pub(super) base_ms: u64,
    /// 主维度最近一拍游戏毫秒，换进额外维度时复用同一单调时钟。
    pub(super) world_ms: u64,
    /// 活跃炽隙守卫的当前生命值（内存态）。
    pub(super) sentinel_hp: BTreeMap<u64, u32>,
    /// 活跃炽隙守卫的下一次攻击可用毫秒。
    pub(super) sentinel_next_ms: BTreeMap<u64, u64>,
    /// 玩家近战攻击节拍冷却结束毫秒。
    pub(super) player_swing_ms: BTreeMap<u64, u64>,
    /// 玩家传送门防乒乓冷却结束毫秒。
    pub(super) portal_cooldown_ms: BTreeMap<PlayerId, u64>,
    /// 炽隙维度裂隙堡垒初始守卫是否已尝试播种。
    pub(super) guards_seeded: bool,
    /// 炽隙维度原点安全返程门是否已确保放置。
    pub(super) cinder_return_placed: bool,
    /// 待交由 `life_tick` 结算的主线敌怪/首领命中队列。
    pub(super) pending_hits: Vec<MobHit>,
    /// 界核守卫的飞行进度（内存态）。
    pub(super) flight: super::combat_step::flight::Flight,
}

impl Default for MainlineHost {
    fn default() -> Self {
        Self {
            rev: 0,
            ledger: MainlineLedger::new(),
            seed: 0,
            base_ms: 0,
            world_ms: 0,
            sentinel_hp: BTreeMap::new(),
            sentinel_next_ms: BTreeMap::new(),
            player_swing_ms: BTreeMap::new(),
            portal_cooldown_ms: BTreeMap::new(),
            guards_seeded: false,
            cinder_return_placed: false,
            pending_hits: Vec::new(),
            flight: Default::default(),
        }
    }
}

impl MainlineHost {
    /// 新放出的守卫按 `hp` 记满血。
    pub(super) fn full_hp(&mut self, id: u64, hp: u32) {
        self.sentinel_hp.insert(id, hp);
    }

    /// 正在交战中的首领。
    pub(super) fn active_warden(&self) -> Option<WardenState> {
        self.ledger.warden.filter(WardenState::is_active)
    }

    /// 通关页的死亡次数；随主线账本一起存档。
    pub(in crate::authority) fn note_death(&mut self) {
        self.ledger.record_death();
    }

    /// 从存档打开主线宿主；旧存档无该域时返回版本 1 的空账本。
    pub(in crate::authority) fn open(store: &mut dyn StateStore, seed: i64) -> Result<Self> {
        let ledger = match store.read_state(DOMAIN)? {
            Some(bytes) => {
                decode_ledger(&bytes).map_err(|e| anyhow::anyhow!("decode {DOMAIN} failed: {e}"))?
            }
            None => MainlineLedger::new(),
        };
        let (rev, base_ms) = match store.read_state(REV_DOMAIN)? {
            Some(bytes) if bytes.len() == 8 => (u64::from_le_bytes(bytes.try_into().unwrap()), 0),
            Some(bytes) if bytes.len() == 16 => {
                let rev = u64::from_le_bytes(bytes[..8].try_into().unwrap());
                let clock = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
                (rev, clock)
            }
            Some(_) => anyhow::bail!("{REV_DOMAIN} 长度无效"),
            None => (0, 0),
        };
        Ok(Self {
            rev,
            ledger,
            seed,
            base_ms,
            world_ms: 0,
            sentinel_hp: BTreeMap::new(),
            sentinel_next_ms: BTreeMap::new(),
            player_swing_ms: BTreeMap::new(),
            portal_cooldown_ms: BTreeMap::new(),
            guards_seeded: false,
            cinder_return_placed: false,
            pending_hits: Vec::new(),
            flight: Default::default(),
        })
    }

    /// 安全边界持久化：仅在产生过主线记录或进度时写入，保持未使用世界零额外域。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.rev == 0 && self.ledger.milestones_mask == 0 && self.ledger.sanctum_anchor.is_none()
        {
            return Ok(());
        }
        let encoded =
            encode_ledger(&self.ledger).map_err(|e| anyhow::anyhow!("encode {DOMAIN}: {e}"))?;
        store.write_state(DOMAIN, &encoded)?;
        let mut meta = [0u8; 16];
        meta[..8].copy_from_slice(&self.rev.to_le_bytes());
        meta[8..16].copy_from_slice(&self.clock().to_le_bytes());
        store.write_state(REV_DOMAIN, &meta)?;
        Ok(())
    }

    /// 返回当前单调主线时钟毫秒。
    pub(super) fn clock(&self) -> u64 {
        self.base_ms.saturating_add(self.world_ms)
    }

    /// 返回确定性圣所锚点（优先取已缓存值，否则由主世界种子算出）。
    pub(super) fn anchor(&self) -> [Coord; 3] {
        self.ledger
            .sanctum_anchor
            .unwrap_or_else(|| sanctum_anchor(self.seed))
    }

    /// 玩家此刻是否处于传送门防乒乓冷却中。
    pub(super) fn in_portal_cooldown(&self, player: PlayerId, now_ms: u64) -> bool {
        self.portal_cooldown_ms
            .get(&player)
            .is_some_and(|&until| now_ms < until)
    }

    /// 写入传送门防乒乓冷却截止毫秒。
    pub(super) fn set_portal_cooldown(&mut self, player: PlayerId, now_ms: u64) {
        self.portal_cooldown_ms
            .insert(player, now_ms.saturating_add(PORTAL_COOLDOWN_MS));
    }

    /// 构造将账本更新为 `next` 的交接日志部分。
    pub(super) fn part(&self, next: &MainlineLedger) -> Result<Part> {
        let next_rev = self.rev.saturating_add(1);
        Ok(Part {
            name: DOMAIN.to_owned(),
            pre: self.rev,
            post: next_rev,
            stage: encode_stage(next_rev, next)?,
        })
    }

    /// 构建面向客户端的只读 HUD 快照与可选通关汇总。
    pub(in crate::authority) fn view(
        &self,
        player_pos: Option<[Coord; 3]>,
    ) -> (MainlineHudSnapshot, Option<MainlineVictorySummary>) {
        (
            self.ledger.hud_snapshot(player_pos),
            self.ledger.victory_summary(),
        )
    }
}

/// 日志写入成功后更新内存修订与账本。
pub(super) fn apply(host: &mut MainlineHost, next: MainlineLedger) {
    host.rev = host.rev.saturating_add(1);
    host.ledger = next;
}

/// 原子提交单独的主线账本变更（无地形/玩家差量时用）。
pub(super) fn commit_ledger(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    ledger_kind: Ledger,
    next: MainlineLedger,
    receipt: &[u8],
) -> Result<()> {
    let part = st.story.mainline.part(&next)?;
    st.log_parts(ledger_kind, who, Handoff::None, vec![part], receipt)?;
    apply(&mut st.story.mainline, next);
    Ok(())
}

/// 编码交接日志阶段字节：`[rev: u64 LE][versioned JSON]`。
fn encode_stage(rev: u64, ledger: &MainlineLedger) -> Result<Vec<u8>> {
    let json = encode_ledger(ledger).map_err(|e| anyhow::anyhow!("encode {DOMAIN}: {e}"))?;
    let mut out = Vec::with_capacity(8 + json.len());
    out.extend_from_slice(&rev.to_le_bytes());
    out.extend_from_slice(&json);
    Ok(out)
}

/// 解码交接日志阶段字节，校验版本与全部结构不变量。
fn decode_stage(stage: &[u8]) -> Result<(u64, MainlineLedger)> {
    ensure!(stage.len() > 8, "{DOMAIN} 日志阶段过短");
    let rev = u64::from_le_bytes(stage[..8].try_into()?);
    let ledger =
        decode_ledger(&stage[8..]).map_err(|e| anyhow::anyhow!("decode {DOMAIN} stage: {e}"))?;
    Ok((rev, ledger))
}

/// 崩溃重放：将主线账本恢复至日志提交后的状态并核对修订一致。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (rev, ledger) = decode_stage(stage)?;
    if rev != post_rev {
        bail!("domain {DOMAIN} redone to revision {rev}, expected {post_rev}");
    }
    st.story.mainline.rev = rev;
    st.story.mainline.ledger = ledger;
    Ok(())
}

/// 崩溃重放时读取主线账本当前单调修订号。
pub(in crate::authority) fn current_rev(st: &AuthorityState) -> u64 {
    st.story.mainline.rev
}
