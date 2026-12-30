//! 从 `plot` 拆出：`advance_with_rain`、`advance_field`、`harvest`。

use super::*;

impl Plot {
    /// 手动收获的地块按雨水窗口追赶。回调返回该时刻是否有足量降雨以及
    /// 本次天气仍有效的最后一毫秒。固定灌溉、土壤和气候在本段内不变。
    pub fn advance_with_rain(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv<'_>,
        pacing_percent: u32,
        rain: impl FnMut(u64) -> (bool, u64),
    ) {
        self.advance_field(now_ms, t, soil, env, true, rain, |_, _| pacing_percent);
    }

    /// 手动收获地块按光照、雨水窗口和逐阶段随机节奏追赶。
    ///
    /// 每个阶段真正开长前先检查 `lit`（不足则阻塞为 [`Block::Dark`] 且不扣养分），
    /// 并调用 `pacing(stage, at_ms)` 获取该阶段耗时百分比（夹紧为 `>= 1`）。
    /// 处于生长中但尚未到期时，即使 `!lit` 也不会强行回退当前阶段。
    #[allow(clippy::too_many_arguments)]
    pub fn advance_field(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv<'_>,
        lit: bool,
        mut rain: impl FnMut(u64) -> (bool, u64),
        mut pacing: impl FnMut(u8, u64) -> u32,
    ) -> Vec<PlotEvent> {
        let mut events = Vec::new();
        let irrigated = env.watered;
        let mut at = self.growth.at;
        while at <= now_ms && !matches!(self.growth.phase, Phase::Ripe | Phase::Beyond) {
            let (wet, end) = if !lit || irrigated {
                (irrigated, now_ms)
            } else {
                rain(at)
            };
            let env = PlotEnv {
                watered: wet,
                ..*env
            };
            let through = end.clamp(at, now_ms);
            let mut pace = |stage, at_ms| pacing(stage, at_ms).max(1);
            // 已阻塞的地块按传入时刻重试，必须在窗口第一毫秒就能重新开长。
            if self.blocked.is_some() {
                events.extend(self.step_to(at, t, soil, &env, lit, false, &mut pace));
            }
            if self.blocked.is_none() {
                events.extend(self.step_to(through, t, soil, &env, lit, false, &mut pace));
            }
            // 沿用存档中的待检查时刻。换帧或重载都无需重放已确认的旱期或暗期。
            if self.blocked.is_some() {
                self.growth.at = through;
            }
            if through == now_ms {
                break;
            }
            at = (through + 1).max(self.growth.at);
        }
        events
    }

    /// 收获已成熟且到期时间不晚于 `now_ms` 的地块，并立即按当前环境尝试开启下一轮生长。
    /// 未成熟或尚未到期时返回 `None`。
    pub fn harvest(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv,
        pacing_percent: u32,
    ) -> Option<PlotEvent> {
        if self.growth.phase != Phase::Ripe || self.growth.at > now_ms {
            return None;
        }
        let def = &t.defs[self.growth.crop as usize];
        let event = self.reap(def, now_ms);
        self.growth.at = now_ms;
        self.blocked = self
            .start_with(now_ms, def, soil, env, true, |_, _| pacing_percent)
            .err();
        Some(event)
    }
}
