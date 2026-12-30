//! 向机器投料并核对右键与背包变化。

mod report;

use self::report::FeedReport;
use crate::bot::{Bot, Stuck};
use crate::link::{FeedClick, FeedReceipt};
use glam::Vec2;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 背包同步与命令回执分别到达。回执成功后继续等背包更新，最多 10 游戏秒。
const INVENTORY_WAIT_FRAMES: u32 = 200;

impl Bot {
    /// 手持原料右键放进去，返回放进了几件。背包没有空格分不开时整叠放入，可能比 `n` 多。
    pub(crate) fn feed(&mut self, at: BlockPos, key: &str, n: u32) -> Result<u32, Stuck> {
        let mut put = 0;
        for _ in 0..12 {
            if put >= n || (put > 0 && self.have(key) == 0) {
                break;
            }
            match self.feed_once(at, key, n - put) {
                Ok(count) => put += count,
                Err((_, true)) if put > 0 => break,
                Err((why, _)) => return Err(why),
            }
        }
        Ok(put)
    }

    fn feed_once(&mut self, at: BlockPos, key: &str, want: u32) -> Result<u32, (Stuck, bool)> {
        let mut report = FeedReport::new(self, at, key, want);
        if report.before != 0 {
            if let Err(why) = self.face(at).and_then(|()| self.hold_some(key, want)) {
                report.problem = Some(why);
            } else {
                self.feed_click(at, key, &mut report);
            }
        }
        report.after = self.have(key);
        let result = report.transferred();
        if self.diary.loud || result == 0 {
            report.window_after = self.window(at);
        }
        if self.diary.loud {
            eprintln!("  · {report}");
        }
        if result == 0 {
            Err((report.to_string(), report.can_keep_partial()))
        } else {
            Ok(result)
        }
    }

    fn feed_click(&mut self, at: BlockPos, key: &str, report: &mut FeedReport) {
        let mut input = match self.aim_tap(at, false) {
            Ok(input) => input,
            Err(why) => {
                report.problem = Some(why);
                return;
            }
        };
        report.before = self.have(key);
        if report.before == 0 {
            return;
        }
        report.player = self.cell();
        let deaths = self.diary.all.deaths;
        self.link.feed_click = Some(FeedClick::new(at, key));
        input.use_pressed = true;
        let (hit, opened) = self.tick_observed(input);
        report.hit = hit.map(|h| [h.cell.x, h.cell.y, h.cell.z]);
        report.opened = opened;
        self.settle();
        let click = self.link.feed_click.take().expect("正在跟踪投料");
        report.receipt = click.finish(&mut self.link.net, opened == Some(at));
        if matches!(report.receipt, FeedReceipt::Accepted(_)) {
            for _ in 0..INVENTORY_WAIT_FRAMES {
                if self.have(key) != report.before || self.diary.all.deaths != deaths {
                    break;
                }
                self.tick(FrameInput::default());
            }
        }
        if self.diary.all.deaths != deaths {
            report.problem = Some("投料期间死亡，背包变化无法核对".into());
        }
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

    /// 转头对准 `at` 并点击一次。
    pub(crate) fn tap(&mut self, at: BlockPos, sneak: bool) -> Result<(), Stuck> {
        let mut input = self.aim_tap(at, sneak)?;
        input.use_pressed = true;
        self.tick(input);
        self.settle();
        Ok(())
    }

    fn aim_tap(&mut self, at: BlockPos, sneak: bool) -> Result<FrameInput, Stuck> {
        let mut input = FrameInput::default();
        input.movement.sneak = sneak;
        // 蹲下眼睛会低一截，蹲稳了再瞄。
        for _ in 0..if sneak { 6 } else { 0 } {
            self.tick(input);
        }
        for _ in 0..12 {
            let point = self
                .sight_on(at)
                .ok_or_else(|| format!("看不见 {}", self.name(at)))?;
            let (mouse_delta, done) = self.turn_to(point);
            input.mouse_delta = mouse_delta;
            self.tick(input);
            if done {
                // 对准后再单独发一帧右键，避免视角转动和射线拾取同帧竞争。
                input.mouse_delta = Vec2::ZERO;
                return Ok(input);
            }
        }
        Err(format!(
            "转向超时，未能点击 {}({},{},{})",
            self.name(at),
            at.x,
            at.y,
            at.z
        ))
    }
}
