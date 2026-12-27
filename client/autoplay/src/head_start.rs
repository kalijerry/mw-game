//! 成品开局：把前面里程碑要拿到的东西直接发给代玩，单独验某个时代，不用从空手做起。
//!
//! 走房主指令 `/cheats on` 和 `/give`。只发成品，不摆设备、不建工厂；这样跑出来的用时
//! 不能和从空手跑的比。

use crate::bot::{Bot, Stuck, DT};
use crate::goals::Goal;
use mw_player::FrameInput;
use std::collections::BTreeMap;

/// 发完指令最多等几帧回话。
const PATIENCE: u32 = 200;

/// `from` 之前所有里程碑的物品和件数（同一样取最多的那次），以及 `from` 的下标。
fn owed(goals: &[Goal], from: &str) -> Option<(usize, BTreeMap<&'static str, u32>)> {
    let at = goals.iter().position(|g| g.name == from)?;
    let mut items = BTreeMap::new();
    for &(item, n) in goals[..at].iter().flat_map(|g| g.items) {
        let have = items.entry(item).or_insert(0);
        *have = n.max(*have);
    }
    Some((at, items))
}

impl Bot {
    /// 发下 `from` 之前的成品，返回该从第几个里程碑做起。
    pub fn start_from(&mut self, goals: &[Goal], from: &str) -> Result<usize, Stuck> {
        let (at, items) = owed(goals, from).ok_or_else(|| format!("没有里程碑“{from}”"))?;
        self.run_line("/cheats on".into())?;
        for (item, n) in items {
            self.run_line(format!("/give {item} {n}"))?;
        }
        // 背包随指令下发，多走几帧装好。
        for _ in 0..20 {
            self.tick(FrameInput::default());
        }
        self.diary = Default::default();
        eprintln!("成品开局：已发下“{from}”之前的东西");
        Ok(at)
    }

    /// 开局发东西：打开作弊后 `/give`，等背包收到。
    pub(crate) fn give(&mut self, item: &str, n: u32) -> Result<(), Stuck> {
        let had = self.have(item);
        self.run_line("/cheats on".into())?;
        self.run_line(format!("/give {item} {n}"))?;
        for _ in 0..200 {
            if self.have(item) >= had + n {
                return Ok(());
            }
            self.tick(FrameInput::default());
        }
        Err(format!("/give {item} {n} 没收到"))
    }

    /// 发一行指令，等它的回执。
    fn run_line(&mut self, line: String) -> Result<(), Stuck> {
        let seen = self.link.net.replies.len();
        self.link.net.server_command(line.clone());
        for _ in 0..PATIENCE {
            self.raw_frame(&FrameInput::default(), DT);
            if let Some((ok, message)) = self.link.net.replies.get(seen) {
                return match ok {
                    true => Ok(()),
                    false => Err(format!("指令 {line} 被拒：{message}")),
                };
            }
        }
        Err(format!("指令 {line} 没有回执"))
    }
}

#[cfg(test)]
mod tests {
    use super::owed;
    use crate::goals::GOALS;

    #[test]
    fn owed_covers_only_the_milestones_before() {
        let (at, items) = owed(GOALS, "铜锭").expect("milestone exists");
        assert_eq!(GOALS[at].name, "铜锭");
        assert_eq!(items.get("furnace"), Some(&1));
        assert!(!items.contains_key("copper_ingot"));
        assert!(owed(GOALS, "没有这一步").is_none());
    }
}
