//! 向机器投料、右键点击与失败诊断信息格式化。

use crate::bot::{Bot, Stuck};
use crate::gather::REACH;
use glam::Vec2;
use mw_play::MachineWindow;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 一次投料尝试的诊断快照，用于区分未持有原料、目标偏移与交互后背包未减少。
pub(crate) struct FeedReport<'a> {
    pub name: &'a str,
    pub at: BlockPos,
    pub player: BlockPos,
    pub hit: Option<[Coord; 3]>,
    pub key: &'a str,
    pub want: u32,
    pub before: u32,
    pub after: u32,
    pub input_before: Option<u32>,
    pub input_after: Option<u32>,
    pub window: Option<&'a MachineWindow>,
}

/// 格式化机器窗口状态：原料格、成品格、选中配方与停工码。
pub(crate) fn format_window_state(window: Option<&MachineWindow>) -> String {
    window.map_or_else(
        || "开不出窗口".to_owned(),
        |w| {
            let choice = w
                .choice
                .and_then(|id| w.recipes.iter().find(|r| r.id == id));
            let product = choice.and_then(|r| r.outputs.first());
            format!(
                "原料格 {:?}，成品格 {:?}，选着 {product:?}，配方ID {:?}，停工码 {}",
                w.inputs, w.outputs, w.choice, w.reason
            )
        },
    )
}

fn format_opt_count(v: Option<u32>) -> String {
    v.map_or_else(|| "?".to_owned(), |n| n.to_string())
}

fn format_hit(hit: Option<[Coord; 3]>) -> String {
    hit.map_or_else(
        || "无".to_owned(),
        |h| format!("({},{},{})", h[0], h[1], h[2]),
    )
}

/// 生成投料失败的可读原因，明确区分未持有原料、命中偏移与交互后背包未减少。
pub(crate) fn format_feed_failure(r: &FeedReport<'_>) -> String {
    let target = format!("{}({},{},{})", r.name, r.at.x, r.at.y, r.at.z);
    let me = format!("({},{},{})", r.player.x, r.player.y, r.player.z);
    let state = format_window_state(r.window);
    if r.before == 0 {
        return format!(
            "未持有原料 {}，无法向 {target} 投料（需要 {}，背包 0；玩家 {me}；{state}）",
            r.key, r.want
        );
    }
    let want_hit = [r.at.x, r.at.y, r.at.z];
    if let Some(h) = r.hit.filter(|&h| h != want_hit) {
        return format!(
            "投料目标偏移：向 {target} 投 {} 时实际命中 {}（需要 {}，背包 {}->{}，输入槽 {}->{}；玩家 {me}；{state}）",
            r.key,
            format_hit(Some(h)),
            r.want,
            r.before,
            r.after,
            format_opt_count(r.input_before),
            format_opt_count(r.input_after),
        );
    }
    format!(
        "{target} 不收 {}：交互后背包未减少（需要 {}，背包 {}->{}，输入槽 {}->{}，命中 {}，玩家 {me}；{state}）",
        r.key,
        r.want,
        r.before,
        r.after,
        format_opt_count(r.input_before),
        format_opt_count(r.input_after),
        format_hit(r.hit),
    )
}

fn input_count_in(window: Option<&MachineWindow>, key: &str) -> Option<u32> {
    window.map(|w| {
        w.inputs
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, n)| *n)
            .sum()
    })
}

impl Bot {
    /// 手持原料右键放进去，返回放进了几件。背包没有空格分不开时整叠放入，可能比 `n` 多。
    pub(crate) fn feed(&mut self, at: BlockPos, key: &str, n: u32) -> Result<u32, Stuck> {
        let before = self.have(key);
        let input_before = input_count_in(self.window(at).as_ref(), key);
        if before == 0 {
            return Err(self.refused(at, key, n, before, input_before, None));
        }
        let mut last_hit = None;
        for _ in 0..12 {
            let now = self.have(key);
            if before.saturating_sub(now) >= n || now == 0 {
                break;
            }
            self.face(at)?;
            self.hold_some(key, n - before.saturating_sub(now))?;
            let had = self.have(key);
            let hit = self.tap(at, false)?;
            last_hit = hit;
            if self.have(key) == had {
                break;
            }
        }
        match before.saturating_sub(self.have(key)) {
            0 => Err(self.refused(at, key, n, before, input_before, last_hit)),
            put => Ok(put),
        }
    }

    /// 放不进去时把目标格、玩家格、命中格、背包与输入槽变化及配方状态一起报出来。
    fn refused(
        &mut self,
        at: BlockPos,
        key: &str,
        want: u32,
        before: u32,
        input_before: Option<u32>,
        hit: Option<[Coord; 3]>,
    ) -> Stuck {
        let after = self.have(key);
        let player = self.cell();
        let name = self.name(at).to_owned();
        let window = self.window(at);
        let input_after = input_count_in(window.as_ref(), key);
        format_feed_failure(&FeedReport {
            name: &name,
            at,
            player,
            hit,
            key,
            want,
            before,
            after,
            input_before,
            input_after,
            window: window.as_ref(),
        })
    }

    /// 手上恰好拿 `n` 件：整叠比这多就先分出一叠来，没有空格就拿整叠。
    fn hold_some(&mut self, key: &str, n: u32) -> Result<(), Stuck> {
        let slot = self.slot_of(key).ok_or_else(|| format!("手上没有 {key}"))?;
        let has = self.inv.inv.get(slot).map_or(0, |s| s.count);
        match self.empty_slot() {
            Some(to) if has > n => {
                self.click_slot(slot)?;
                self.put(to, 5, n)?;
                self.click_slot(slot)?;
                self.hold_slot(to)
            }
            _ => self.hold_slot(slot),
        }
    }

    /// 转头对准 `at` 并点击一次（若 `sneak` 为真则先蹲稳），返回实际命中的方块坐标。
    pub(crate) fn tap(&mut self, at: BlockPos, sneak: bool) -> Result<Option<[Coord; 3]>, Stuck> {
        let mut input = FrameInput::default();
        input.movement.sneak = sneak;
        // 蹲下眼睛会低一截，蹲稳了再瞄。
        for _ in 0..if sneak { 6 } else { 0 } {
            self.tick(input);
        }
        let mut aligned = false;
        let mut target_dir = None;
        for _ in 0..12 {
            let point = self
                .sight_on(at)
                .ok_or_else(|| format!("看不见 {}", self.name(at)))?;
            let (mouse_delta, done) = self.turn_to(point);
            input.mouse_delta = mouse_delta;
            input.use_pressed = false;
            self.tick(input);
            if done {
                aligned = true;
                target_dir = Some((point - self.eye()).normalize_or_zero());
                break;
            }
        }
        if !aligned {
            return Err(format!(
                "转向超时，未能点击 {}({},{},{})",
                self.name(at),
                at.x,
                at.y,
                at.z
            ));
        }
        // 对准后再单独发一帧右键，避免视角转动和射线拾取同帧竞争。
        let hit = target_dir.and_then(|dir| self.game.pick_far(self.eye(), dir, REACH + 0.4));
        input.mouse_delta = Vec2::ZERO;
        input.use_pressed = true;
        self.tick(input);
        self.settle();
        Ok(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_report<'a>(
        before: u32,
        after: u32,
        hit: Option<[Coord; 3]>,
        window: Option<&'a MachineWindow>,
    ) -> FeedReport<'a> {
        FeedReport {
            name: "base:assembler",
            at: BlockPos::new(21, 76, -273),
            player: BlockPos::new(20, 76, -274),
            hit,
            key: "gear",
            want: 2,
            before,
            after,
            input_before: Some(0),
            input_after: Some(0),
            window,
        }
    }

    #[test]
    fn distinguishes_missing_item_from_unchanged_after_interact() {
        let missing = format_feed_failure(&sample_report(0, 0, None, None));
        assert!(missing.contains("未持有原料 gear"), "{missing}");
        assert!(missing.contains("base:assembler(21,76,-273)"), "{missing}");
        assert!(missing.contains("玩家 (20,76,-274)"), "{missing}");
        assert!(!missing.contains("不收 gear"), "{missing}");

        let refused = format_feed_failure(&sample_report(2, 2, Some([21, 76, -273]), None));
        assert!(refused.contains("不收 gear"), "{refused}");
        assert!(refused.contains("交互后背包未减少"), "{refused}");
        assert!(refused.contains("背包 2->2"), "{refused}");
        assert!(refused.contains("输入槽 0->0"), "{refused}");
        assert!(refused.contains("命中 (21,76,-273)"), "{refused}");
    }

    #[test]
    fn reports_target_mismatch_when_ray_hits_different_block() {
        let msg = format_feed_failure(&sample_report(2, 2, Some([20, 76, -273]), None));
        assert!(msg.contains("投料目标偏移"), "{msg}");
        assert!(msg.contains("实际命中 (20,76,-273)"), "{msg}");
        assert!(msg.contains("base:assembler(21,76,-273)"), "{msg}");
    }
}
