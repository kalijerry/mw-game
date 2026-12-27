//! 仪式祭台的只读视图，以及宿主据它取世界请求、从背包收供奉物的接口。

use crate::altar_field::GROWTH_OFFERING;
use crate::store::STORE_ID;
use mw_rites::magic_ritual_circles_1::TEMPO_PCT;
use mw_runtime::sites::supply_link::{Haste, Hastes, Pulse, Pulses};
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};
use std::collections::BTreeMap;

/// 祭台的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AltarView {
    pub(crate) summon: crate::altar_summon::Summon,
    /// 当前储量。
    pub cur: u32,
    /// 储量上限。
    pub cap: u32,
    /// 每秒回复。
    pub regen_per_s: u32,
    /// 供奉台上的供奉物。
    pub offerings: BTreeMap<String, u32>,
    /// 累计启动次数；效果系统据此认出新的一次。
    pub launched: u32,
    /// 最近一次启动的仪式标识。
    pub last: Option<String>,
    /// 认出的法阵半径，没有法阵是 0。
    pub circle: u32,
    /// 谐场回涌还要冷却多久（游戏毫秒）。
    pub echo_wait_ms: u64,
    /// 安宁还剩多久（游戏毫秒），0 表示没有生效。
    pub calm_left_ms: u64,
    /// 安宁生效时不刷敌怪的半径（格）。
    pub calm_radius: u32,
    /// 润泽还剩多久（游戏毫秒），0 表示没有生效。
    pub wet_left_ms: u64,
    /// 润泽生效时保湿的半径（格）。
    pub wet_radius: u32,
    /// 待送达的补谐半径，0 表示没有。
    pub refill_radius: u32,
    /// 丰收还剩多久（游戏毫秒），0 表示没有生效。
    pub bounty_left_ms: u64,
    /// 丰收生效时的半径（格）。
    pub bounty_radius: u32,
    /// 催工还剩多久（游戏毫秒），0 表示没有生效。
    pub tempo_left_ms: u64,
    /// 催工生效时的半径（格）。
    pub tempo_radius: u32,
    /// 挂着的世界请求。
    pub requests: Vec<WorldRequest>,
}

impl Hastes for AltarView {
    fn haste(&self) -> Option<Haste> {
        (self.tempo_left_ms > 0).then_some(Haste {
            radius: self.tempo_radius,
            pct: TEMPO_PCT,
            left_ms: self.tempo_left_ms,
        })
    }
}

impl Pulses for AltarView {
    fn pulse(&self) -> Option<Pulse> {
        (self.refill_radius > 0).then(|| Pulse {
            target: STORE_ID,
            op: "refill",
            args: self.refill_radius.to_string(),
        })
    }
}

impl WorldRequests for AltarView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

/// 供奉台上每种最多放几件。
const OFFER_CAP: u32 = 16;

impl Stocked for AltarView {
    /// 召材产物由宿主取走。
    fn stock(&self) -> Vec<(String, u64)> {
        self.summon.stock()
    }

    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.stock();
        for (id, &n) in &self.offerings {
            if let Some(key) = id.strip_prefix("base:") {
                held.push((key.to_owned(), u64::from(n)));
            }
        }
        held
    }

    fn accepts(&self, item: &str) -> u64 {
        if item == "ritual_planner" {
            return u64::from(!self.offerings.contains_key("base:ritual_planner"));
        }
        if item == "ritual_trigger" {
            return u64::from(self.can_ignite());
        }
        if item != GROWTH_OFFERING.0 {
            return 0;
        }
        let have = self.offerings.get(&format!("base:{item}")).copied();
        u64::from(OFFER_CAP.saturating_sub(have.unwrap_or(0)))
    }
}
