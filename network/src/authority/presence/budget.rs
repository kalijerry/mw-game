//! 玩家位移速度预算：由模拟时间补充，并支持服务端下发击退时的短暂水平速度宽限。
//!
//! 拆出自 `motion.rs` 以控制单文件规模；重复请求与墙钟等待不能额外获得位移，
//! 仅当服务端对在线玩家结算击退时通过 [`Budget::grant_knockback`] 放宽对应窗口内的水平上限。

/// 创造身份的飞行上限，略高于客户端自适应飞行的硬上限（200）。
const CREATIVE_FLIGHT: f32 = 220.;
/// 上下结构时身体翻转、让开方块和两端时钟的误差，合起来最多差这么多格。
const SWITCH_SLACK: f32 = 3.5;
/// 这么久以内再换空间就不再放宽，免得来回换着多走路。
const SWITCH_REST_MS: u64 = 1000;
/// 服务端下发击退后的水平速度宽限窗口（游戏毫秒），覆盖往返延迟与落地滑行。
const KNOCKBACK_WINDOW_MS: u64 = 1_500;
/// 单次击退宽限允许附加的最大水平速度（格/秒），与击退上限一致。
const MAX_KNOCKBACK_BOOST: f32 = 18.0;

/// 分别限制水平、上升与下落速度。涵盖普通行走、疾跑、跳跃、飞行与受击击退。
#[derive(Clone, Copy)]
pub(in crate::authority::presence) struct Budget {
    ms: u64,
    credit: [f32; 3],
    /// 上次换空间的时刻。
    switched: Option<u64>,
    /// 服务端刚下发的击退水平速度宽限（格/秒）及截止游戏时刻（毫秒）。
    kb_boost: Option<(f32, u64)>,
}

impl Budget {
    pub(in crate::authority::presence) fn new(ms: u64) -> Self {
        Self {
            ms,
            credit: [0.1; 3],
            switched: None,
            kb_boost: None,
        }
    }

    /// 额度算到了哪一刻。
    pub(in crate::authority::presence) fn spent_until(&self) -> u64 {
        self.ms
    }

    /// 传送以后重新计，保留换空间的时刻，清除过期击退宽限。
    pub(in crate::authority::presence) fn restart(&self, ms: u64) -> Self {
        Self {
            switched: self.switched,
            ..Self::new(ms)
        }
    }

    /// 服务端向玩家施加水平击退速度 `horiz_m_s`（格/秒）时，在短窗口内放宽水平限速。
    pub(in crate::authority::presence) fn grant_knockback(&mut self, now_ms: u64, horiz_m_s: f32) {
        if !horiz_m_s.is_finite() || horiz_m_s <= 0.0 {
            return;
        }
        let add = horiz_m_s.min(MAX_KNOCKBACK_BOOST);
        let prev = self
            .kb_boost
            .filter(|&(_, until)| now_ms <= until)
            .map_or(0.0, |(s, _)| s);
        let boost = prev.max(add).min(MAX_KNOCKBACK_BOOST);
        let until = now_ms.saturating_add(KNOCKBACK_WINDOW_MS);
        self.kb_boost = Some((boost, until));
    }

    /// 换空间时的位移，`way` 是主世界里的位移。
    pub(in crate::authority::presence) fn switch(
        &self,
        ms: u64,
        way: [f32; 3],
        creative: bool,
    ) -> Option<Self> {
        let rested = self
            .switched
            .is_none_or(|t| ms.saturating_sub(t) >= SWITCH_REST_MS);
        let slack = if rested { SWITCH_SLACK } else { 0. };
        let length = way.iter().map(|v| v * v).sum::<f32>().sqrt();
        let keep = (length - slack).max(0.) / length.max(f32::EPSILON);
        let next = self.consume(ms, [0.; 3], way.map(|v| v * keep), creative)?;
        Some(Self {
            switched: Some(ms),
            ..next
        })
    }

    /// 走 `way` 超出额度时返回最超的那个方向的（要走的距离，最多能走的距离），单位格。
    pub(in crate::authority::presence) fn excess(
        &self,
        ms: u64,
        way: [f32; 3],
        creative: bool,
        horiz_cap: f32,
    ) -> Option<(f32, f32)> {
        let elapsed = ms.saturating_sub(self.ms) as f32 * 0.001;
        let caps = self.speeds(ms, creative, horiz_cap);
        let asked = [way[0].hypot(way[2]), way[1].max(0.), (-way[1]).max(0.)];
        (0..3)
            .map(|k| {
                let time = (self.credit[k] + elapsed).min(0.35);
                (asked[k], time * caps[k])
            })
            .filter(|(asked, limit)| asked > limit)
            .max_by(|a, b| (a.0 - a.1).total_cmp(&(b.0 - b.1)))
    }

    /// 水平、上升、下落三个方向此刻的速度上限（格/秒）。
    fn speeds(&self, ms: u64, creative: bool, horiz_cap: f32) -> [f32; 3] {
        let limit = |normal: f32| if creative { CREATIVE_FLIGHT } else { normal };
        let boost = self.kb_boost.filter(|&(_, until)| ms <= until);
        // `/speed` 开大时创造身份的水平上限一起放大；生存受击退时叠加服务端确认的水平宽限。
        let across = if creative {
            CREATIVE_FLIGHT * (horiz_cap / 22.).max(1.)
        } else {
            horiz_cap + boost.map_or(0.0, |(s, _)| s)
        };
        [across, limit(16.), limit(55.)]
    }

    /// `creative` 取服务端记录的身份，不听客户端自报。
    pub(in crate::authority::presence) fn consume(
        &self,
        ms: u64,
        from: [f32; 3],
        to: [f32; 3],
        creative: bool,
    ) -> Option<Self> {
        self.consume_capped(ms, from, to, creative, 22.)
    }

    /// 同 [`Self::consume`]，允许按饥饿等限制收紧水平速度上限。
    pub(in crate::authority::presence) fn consume_capped(
        &self,
        ms: u64,
        from: [f32; 3],
        to: [f32; 3],
        creative: bool,
        horiz_cap: f32,
    ) -> Option<Self> {
        let elapsed = ms.saturating_sub(self.ms) as f32 * 0.001;
        let dy = to[1] - from[1];
        let kb_boost = self.kb_boost.filter(|&(_, until)| ms <= until);
        let caps = self.speeds(ms, creative, horiz_cap);
        let costs = [
            (to[0] - from[0]).hypot(to[2] - from[2]) / caps[0],
            dy.max(0.) / caps[1],
            (-dy).max(0.) / caps[2],
        ];
        let mut credit = self.credit;
        for (available, used) in credit.iter_mut().zip(costs) {
            *available = (*available + elapsed).min(0.35) - used;
            if *available < 0. {
                return None;
            }
        }
        Some(Self {
            ms,
            credit,
            kb_boost,
            ..*self
        })
    }
}

impl super::Players {
    /// 服务端向在线玩家下发击退冲量（毫米每秒）时同步放宽短窗口水平限速与被动速度，避免低饱食等场景误判回弹。
    pub(in crate::authority) fn grant_knockback(
        &mut self,
        id: mw_session::PlayerId,
        now_ms: u64,
        kb_mm_s: [i32; 3],
    ) {
        if kb_mm_s == [0; 3] {
            return;
        }
        let Some(entry) = self.0.get_mut(&id) else {
            return;
        };
        let dv = kb_mm_s.map(|v| v as f32 / 1_000.0);
        entry.budget.grant_knockback(now_ms, dv[0].hypot(dv[2]));
        let cap = mw_wire::MAX_REL_SPEED;
        entry.rel_vel[0] = (entry.rel_vel[0] + dv[0]).clamp(-cap, cap);
        entry.rel_vel[1] = entry.rel_vel[1].max(dv[1]).clamp(-cap, cap);
        entry.rel_vel[2] = (entry.rel_vel[2] + dv[2]).clamp(-cap, cap);
        entry.mode = mw_wire::MotionMode::Passive;
        entry.version = entry.version.saturating_add(1);
    }
}
