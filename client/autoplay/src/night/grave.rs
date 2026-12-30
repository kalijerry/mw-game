//! 从 `night` 拆出：死后回去取回遗物箱里的东西。

use super::*;
use mw_world::BlockRegistry;

/// 同一遗物箱的最大连续失败/重试上限。
pub(crate) const MAX_GRAVE_ATTEMPTS: u32 = 2;

/// 判定是否应放弃当前遗物箱并返回放弃原因。
pub(crate) fn grave_abandon_reason(
    tries: u32,
    died: bool,
    near_lava: bool,
    lava_deaths: u32,
    max_attempts: u32,
) -> Option<&'static str> {
    if lava_deaths >= 2 {
        return Some("连续死于岩浆");
    }
    if near_lava {
        return Some("附近有岩浆");
    }
    if died {
        return Some("取箱途中死亡，视为高危");
    }
    if tries.saturating_add(1) >= max_attempts {
        return Some("超过重试上限");
    }
    None
}

/// 判定这次死亡是否应把遗物箱加入待取队列。
/// 死于岩浆时遗物箱紧邻或浸在岩浆中，且重生后远端区块未载入无法预检，入队易导致回跑再死。
pub(crate) fn should_queue_grave(source: mw_play::DamageSource, lava_deaths: u32) -> bool {
    source != mw_play::DamageSource::Lava && lava_deaths < 2
}

impl Bot {
    /// 死过的话，天亮后回去拿遗物箱；高危（岩浆、取箱死亡）或超过重试上限则放弃并回退重建基础工具。
    pub fn fetch_grave(&mut self) {
        if self.resting || self.dark() {
            return;
        }
        if self.lava_deaths >= 2 {
            if !self.graves.is_empty() {
                self.diary.note("连续死于岩浆，清空待取遗物箱");
                self.graves.clear();
            }
            return;
        }
        let cur_dim = self.game.active_dimension_slug().to_owned();
        let Some(idx) = self.graves.iter().rposition(|(d, _, _)| d == &cur_dim) else {
            return;
        };
        let (dim, at, tries) = self.graves.remove(idx);
        let max_attempts = MAX_GRAVE_ATTEMPTS.min(MOST_TRIPS);
        if self.grave_near_lava(at) {
            self.diary
                .note(format!("遗物箱附近有岩浆，放弃 {},{},{}", at.x, at.y, at.z));
            return;
        }
        let deaths_before = self.diary.all.deaths;
        let graves_before = self.graves.len();
        self.resting = true;
        let res = self.empty_grave(at);
        self.resting = false;
        let died = self.diary.all.deaths > deaths_before;
        if let Err(e) = &res {
            self.diary.note(format!("遗物箱没拿到：{e}"));
        }
        if died || res.is_err() {
            let near_lava = self.grave_near_lava(at);
            if let Some(reason) =
                grave_abandon_reason(tries, died, near_lava, self.lava_deaths, max_attempts)
            {
                if died && self.graves.len() > graves_before {
                    self.graves.truncate(graves_before);
                }
                self.diary.note(format!(
                    "放弃高危遗物箱 {},{},{}（{}），回退重建基础工具",
                    at.x, at.y, at.z, reason
                ));
            } else {
                self.graves.push((dim, at, tries + 1));
            }
        }
    }

    /// 检查遗物箱周围 2 格立方范围内是否存在岩浆方块。
    pub(crate) fn grave_near_lava(&self, at: BlockPos) -> bool {
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    let p = at.offset([dx, dy, dz]);
                    if self
                        .game
                        .block(p)
                        .and_then(|id| self.game.registry().def(id))
                        .is_some_and(|d| d.liquid && d.name.contains("lava"))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn empty_grave(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let deaths = self.diary.all.deaths;
        let _ = self.tidy();
        self.open(at, |o| o.chest.is_some())?;
        let full = |s: &mut Self| {
            let chest = s.game.chest_at(at)?;
            let chest = chest.read().unwrap_or_else(|e| e.into_inner());
            let slots = chest.slots().iter().enumerate();
            Some(
                slots
                    .filter_map(|(i, s)| Some((i, (*s)?.count)))
                    .collect::<Vec<_>>(),
            )
        };
        let mut took = 0u32;
        for (slot, count) in full(self).ok_or("遗物箱不见了")? {
            if self.diary.all.deaths > deaths {
                return Err("取遗物箱时死了".into());
            }
            if self.eye().distance(crate::path::mid(at)) > 4.2 {
                self.open(at, |o| o.chest.is_some())?;
            }
            match self.click(boxed(at, 0, slot, count)) {
                Ok(()) => took += 1,
                Err(e) if e.contains("放不下") && took > 0 => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{grave_abandon_reason, should_queue_grave, MAX_GRAVE_ATTEMPTS};
    use mw_play::DamageSource;

    #[test]
    fn skips_lava_death_when_queueing_grave() {
        assert!(!should_queue_grave(DamageSource::Lava, 1));
        assert!(!should_queue_grave(DamageSource::Lava, 2));
        assert!(!should_queue_grave(DamageSource::Fall, 2));
        assert!(should_queue_grave(DamageSource::Fall, 0));
        assert!(should_queue_grave(DamageSource::Fall, 1));
    }

    #[test]
    fn abandons_when_attempts_reach_cap() {
        assert_eq!(
            grave_abandon_reason(0, false, false, 0, MAX_GRAVE_ATTEMPTS),
            None
        );
        assert_eq!(
            grave_abandon_reason(MAX_GRAVE_ATTEMPTS - 1, false, false, 0, MAX_GRAVE_ATTEMPTS),
            Some("超过重试上限")
        );
    }

    #[test]
    fn abandons_on_death_or_lava() {
        assert_eq!(
            grave_abandon_reason(0, true, false, 0, MAX_GRAVE_ATTEMPTS),
            Some("取箱途中死亡，视为高危")
        );
        assert_eq!(
            grave_abandon_reason(0, false, true, 0, MAX_GRAVE_ATTEMPTS),
            Some("附近有岩浆")
        );
        assert_eq!(
            grave_abandon_reason(0, false, false, 2, MAX_GRAVE_ATTEMPTS),
            Some("连续死于岩浆")
        );
    }
}
