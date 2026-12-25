//! `magic_progress` 的命令解析与校验（先完整校验再写入，失败不改状态）。

use super::{MagicProgress, ALL_MILESTONE_EVENTS, SURVEY_ZONE_COUNT};
use mw_mod_magic::{StableRunTracker, WarpGuard};
use mw_runtime::BlockPos;
use std::str::FromStr;

const MILESTONE_KEYS: [&str; 7] = [
    "extracted",
    "infused",
    "wand_assembled",
    "network_order_done",
    "field_core_placed",
    "altar_infused",
    "ritual_done",
];

fn parse_field<T: FromStr>(raw: &str, label: &str) -> Result<T, String> {
    raw.parse().map_err(|_| format!("{label}无效"))
}

fn parse_flag(raw: &str) -> Result<bool, String> {
    match raw {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("允许标志应为 0 或 1".into()),
    }
}

fn parse_pos(x: &str, y: &str, z: &str) -> Result<BlockPos, String> {
    Ok(BlockPos::new(
        parse_field(x, "x")?,
        parse_field(y, "y")?,
        parse_field(z, "z")?,
    ))
}

impl MagicProgress {
    fn apply_warp(&mut self, now_ms: u64, pos: BlockPos, guard: WarpGuard) -> Vec<u8> {
        self.settle_stable(now_ms);
        let view = guard.view();
        if guard.counter() == 0 {
            self.warps.remove(&pos);
        } else {
            self.warps.insert(pos, guard);
        }
        let total = self.total_warp();
        if total > 0 {
            self.stable_run.step(0, total);
        }
        self.sync_pending = true;
        let mut out = Vec::with_capacity(5);
        out.extend(view.counter.to_le_bytes());
        out.push(u8::from(view.can_start));
        out
    }

    fn apply_warp_op(
        &mut self,
        now_ms: u64,
        finishing: bool,
        args: &[&str],
    ) -> Result<Vec<u8>, String> {
        let [x, y, z, amount, allow, room] = args else {
            return Err("不认识的操作或参数".into());
        };
        let pos = parse_pos(x, y, z)?;
        let amount = parse_field(
            amount,
            if finishing {
                "游离量"
            } else {
                "失稳增量"
            },
        )?;
        let allow = parse_flag(allow)?;
        let room = parse_field(room, "出口空位")?;
        let mut guard = self.warps.get(&pos).cloned().unwrap_or_default();
        let res = if finishing {
            guard.finish_started(amount, allow, room)
        } else {
            guard.on_craft(amount, allow, room)
        };
        res.map_err(|_| "注谐台失稳停机或输出保护拒绝".to_owned())?;
        Ok(self.apply_warp(now_ms, pos, guard))
    }

    pub(super) fn run_command(&mut self, now_ms: u64, text: &str) -> Result<Vec<u8>, String> {
        let words: Vec<&str> = text.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["warp_craft", rest @ ..] => self.apply_warp_op(now_ms, false, rest),
            ["warp_finish", rest @ ..] => self.apply_warp_op(now_ms, true, rest),
            ["stabilize", x, y, z] => {
                let pos = parse_pos(x, y, z)?;
                self.settle_stable(now_ms);
                self.warps.remove(&pos);
                self.sync_pending = true;
                Ok(Vec::new())
            }
            ["survey", n] => {
                let n: u8 = parse_field(n, "勘测区数")?;
                if usize::from(n) > SURVEY_ZONE_COUNT {
                    return Err("勘测区数超出上限".into());
                }
                self.settle_stable(now_ms);
                self.surveyed_zones = self.surveyed_zones.max(n);
                self.sync_pending = true;
                Ok(Vec::new())
            }
            ["crystal"] => {
                self.settle_stable(now_ms);
                self.crystal_infused = true;
                self.sync_pending = true;
                Ok(Vec::new())
            }
            ["ritual", count] => {
                let count: u32 = parse_field(count, "高阶仪式次数")?;
                self.settle_stable(now_ms);
                self.recorded_high_rituals = self.recorded_high_rituals.max(count);
                self.sync_pending = true;
                Ok(Vec::new())
            }
            ["milestone", key] => {
                let idx = MILESTONE_KEYS
                    .iter()
                    .position(|&k| k == *key)
                    .ok_or("未知里程碑")?;
                self.settle_stable(now_ms);
                let fresh = self.milestones.record(ALL_MILESTONE_EVENTS[idx]).is_some();
                self.milestones_mask |= 1u8 << idx;
                self.sync_pending = true;
                Ok(vec![u8::from(fresh)])
            }
            ["stable_target", ms] => {
                let next = StableRunTracker::with_target(parse_field(ms, "稳态时长")?)?;
                self.settled_ms = now_ms;
                self.stable_run = next;
                self.sync_pending = true;
                Ok(Vec::new())
            }
            ["sync"] => {
                self.settle_stable(now_ms);
                self.sync_pending = true;
                Ok(Vec::new())
            }
            ["ack_victory"] => {
                if !self.victory.settled {
                    return Err("魔法主线尚未通关".into());
                }
                let fresh = !self.announced;
                self.announced = true;
                Ok(vec![u8::from(fresh)])
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }
}
