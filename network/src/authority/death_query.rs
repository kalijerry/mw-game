//! 死亡通知查询（`MWO1`）：客户端按票据轮询自己最近一次已办完的死亡，服务端只回比 `after` 新的。
//!
//! 请求为标记、32 字节票据与 `after u64`（客户端已见过的最大死亡序号，从未见过为 0）。
//! 回复定长：`死亡序号 u64 · 有无遗物箱 u8 · 箱坐标三个定长分量 · 移入总件数 u32 · 死因 u8`，
//! 全部小端。没有比 `after` 更新的死亡时序号为 0，其余字段全 0。
//! 通知随体征分片落盘（见 `vitals_io`），重启后仍能取到；序号与体征域的死亡序号同一计数，
//! 同一序号至多通知一次内容，重复轮询得到同样的字节。

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use crate::cells;
use anyhow::{Context, Result};
use mw_actions::life::LifeAction;
use mw_coord::Coord;
use mw_mod_vitals::{DamageSource, Intent, Op, VitalsDomain, VitalsState};
use mw_runtime::action::Domain;
use mw_session::PlayerId;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const DEATH_REQUEST: &[u8; 4] = b"MWO1";

/// 箱坐标在回复里的起点。
const AT: usize = 9;
/// 回复的固定长度。
pub const DEATH_NOTICE_LEN: usize = AT + cells::BYTES + 5;

/// 一次已办完的死亡：遗物箱落在哪、移入了多少件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeathNotice {
    /// 体征域的死亡序号，从 1 起。
    pub seq: u64,
    /// 遗物箱的世界坐标；没放箱（创造模式、没有物品、散落成掉落物）为 `None`。
    pub relic: Option<[Coord; 3]>,
    /// 移入遗物箱的物品总件数；散落成掉落物时为 0。
    pub moved: u32,
    /// 致死来源（生物攻击不带种类）。
    pub cause: DamageSource,
}

impl DeathNotice {
    /// 没有更新的死亡。
    pub const NONE: Self = Self {
        seq: 0,
        relic: None,
        moved: 0,
        cause: DamageSource::Other,
    };

    /// 编码为定长小端字节。
    pub fn encode(&self) -> [u8; DEATH_NOTICE_LEN] {
        let mut out = [0u8; DEATH_NOTICE_LEN];
        out[0..8].copy_from_slice(&self.seq.to_le_bytes());
        out[8] = u8::from(self.relic.is_some());
        let (relic, tail) = out[AT..].split_at_mut(cells::BYTES);
        relic.copy_from_slice(&cells::bytes(self.relic.unwrap_or([0; 3])));
        tail[..4].copy_from_slice(&self.moved.to_le_bytes());
        tail[4] = self.cause.code();
        out
    }

    /// 解码，拒绝长度不符、无箱却带坐标或件数的字节。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let raw: &[u8; DEATH_NOTICE_LEN] = bytes.try_into().context("bad death notice length")?;
        let (pos, tail) = cells::split(&raw[AT..])?;
        let moved = u32::from_le_bytes(tail[..4].try_into()?);
        let relic = match raw[8] {
            0 => {
                anyhow::ensure!(pos == [0; 3] && moved == 0, "absent relic carries data");
                None
            }
            1 => Some(pos),
            _ => anyhow::bail!("invalid relic flag"),
        };
        Ok(Self {
            seq: u64::from_le_bytes(raw[0..8].try_into()?),
            relic,
            moved,
            cause: DamageSource::from_code(tail[4]).context("unknown death cause")?,
        })
    }

    /// 从回复流读出一份通知。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut raw = [0u8; DEATH_NOTICE_LEN];
        reader.read_exact(&mut raw).await?;
        Self::decode(&raw)
    }
}

/// 这个动作若致死，死因是什么。`Tick` 的来源由体征域在动手前的副本上预演得出。
pub(super) fn cause_of(vitals: &VitalsState, player: u64, action: &LifeAction) -> DamageSource {
    let op = match *action {
        LifeAction::Damage { cause, .. } => return cause,
        LifeAction::Tick { dt_ms, env, .. } => Op::Tick { dt_ms, env },
        _ => return DamageSource::Other,
    };
    let intent = Intent {
        player,
        expect_rev: None,
        op,
    };
    VitalsDomain::check(vitals, &intent)
        .ok()
        .and_then(|c| {
            c.plan
                .outcome
                .death
                .map(|d| d.source)
                .or_else(|| c.plan.outcome.hits.last().map(|h| h.source))
        })
        .unwrap_or(DamageSource::Other)
}

/// 受击同步文本里的伤害来源标签，与客户端 `apply_remote_status` 约定一致。
fn source_tag(source: DamageSource) -> &'static str {
    match source {
        DamageSource::Mob(_) => "mob",
        DamageSource::Fall => "fall",
        DamageSource::Drowning => "drown",
        DamageSource::Suffocation => "suffocate",
        DamageSource::Lava => "lava",
        DamageSource::Fire => "fire",
        DamageSource::Starvation => "starve",
        DamageSource::Freeze => "freeze",
        DamageSource::Wither => "wither",
        DamageSource::Poison => "poison",
        DamageSource::Magic => "magic",
        DamageSource::Void => "void",
        DamageSource::Explosion => "blast",
        DamageSource::Turret | DamageSource::Command | DamageSource::Other => "other",
    }
}

/// 本玩家此刻的体征与饮食文本：首行 `生命 氧气毫秒`，次行饮食记录，后续可选 0..=4 行 `hurt ...`。
pub(super) fn status(st: &AuthorityState, player: PlayerId) -> String {
    use std::fmt::Write;
    let Some(rec) = st.life.vitals.rec(player.0) else {
        return String::new();
    };
    let diet = st
        .life
        .diets
        .get(player.0)
        .map(|d| d.text())
        .unwrap_or_default();
    let mut out = format!("{} {}\n{diet}", rec.health(), rec.air_ms());
    for h in st.life.vitals.recent_hurts(player.0) {
        let [vx, vy, vz] = h.knockback_mm_s;
        let (has_from, [fx, fy, fz]) = match h.from_mm {
            Some(pos) => (1u8, pos),
            None => (0u8, [0; 3]),
        };
        let tag = source_tag(h.source);
        let _ = write!(
            out,
            "\nhurt {} {tag} {} {vx} {vy} {vz} {has_from} {fx} {fy} {fz}",
            h.seq, h.amount
        );
    }
    if let Some(shield) = st.combat_shield_status(player, st.world.now_ms()) {
        let _ = write!(out, "\n{shield}");
    }
    for eff in rec.effects().iter() {
        let _ = write!(
            out,
            "\neffect {} {} {}",
            eff.kind.code(),
            eff.amplifier,
            eff.remaining_ms
        );
    }
    out.push_str(&super::circuit::notes::status_lines(st, player));
    out
}

/// 在模拟线程上鉴权并读取：只回比 `after` 新的最近一次死亡，且玩家此刻仍是死亡状态。
/// 重生之后旧通知不再发出，重连或重启的客户端不会把已活过来的玩家当成死者。
pub(super) fn answer(st: &mut AuthorityState, player: PlayerId, after: u64) -> DeathNotice {
    st.life
        .vitals
        .notice(player.0)
        .filter(|_| st.life.vitals.rec(player.0).is_some_and(|r| r.is_dead()))
        .filter(|n| n.seq > after)
        .unwrap_or(DeathNotice::NONE)
}

impl AuthorityService {
    pub(crate) async fn respond_death(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut after = [0u8; 8];
        reader.read_exact(&mut after).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::DeathQuery {
            ticket,
            after: u64::from_le_bytes(after),
            reply,
        })?;
        let (notice, status) = rx.await.context("authority stopped")??;
        let mut out = notice.encode().to_vec();
        let len = u16::try_from(status.len()).context("status too long")?;
        out.extend(len.to_le_bytes());
        out.extend(status.into_bytes());
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_round_trips_and_rejects_malformed_bytes() {
        for n in [
            DeathNotice::NONE,
            DeathNotice {
                seq: 3,
                relic: Some([-4, 70, 9]),
                moved: 12,
                cause: DamageSource::Lava,
            },
            DeathNotice {
                seq: 9,
                relic: None,
                moved: 0,
                cause: DamageSource::Mob(0),
            },
        ] {
            assert_eq!(DeathNotice::decode(&n.encode()).unwrap(), n);
        }
        let mut bad = DeathNotice::NONE.encode();
        bad[8] = 2;
        assert!(DeathNotice::decode(&bad).is_err());
        let mut ghost = DeathNotice::NONE.encode();
        ghost[21] = 1;
        assert!(DeathNotice::decode(&ghost).is_err(), "无箱不得带件数");
        assert!(DeathNotice::decode(&[0; 24]).is_err());
    }
}
