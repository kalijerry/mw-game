//! 成品开局：把前面里程碑要拿到的东西直接发给代玩，单独验某个时代，不用从空手做起。
//!
//! 走房主指令 `/cheats on` 和 `/give`。只发成品，不摆设备、不建工厂；这样跑出来的用时
//! 不能和从空手跑的比。

use crate::bot::{Bot, Stuck, DT};
use crate::goals::Goal;
use mw_player::FrameInput;

/// 发完指令最多等几帧回话。
const PATIENCE: u32 = 200;
/// 成品开局为后续做箱子、合成和拾取至少留下的空位。
const FREE_SLOTS: usize = 4;

/// 成品开局是否继续发放下一件物品：工具优先发放，非工具在剩余空位不足时跳过。
fn should_give_head_start(is_tool: bool, room: usize, reserve: usize) -> bool {
    is_tool || room > reserve
}

/// `from` 之前所有里程碑的物品和件数（同一样取最多的那次），越靠后的里程碑排越前；
/// 以及 `from` 的下标。
fn owed(goals: &[Goal], from: &str) -> Option<(usize, Vec<(&'static str, u32)>)> {
    let at = goals.iter().position(|g| g.name == from)?;
    let mut items: Vec<(&'static str, u32)> = Vec::new();
    for &(item, n) in goals[..at].iter().rev().flat_map(|g| g.items) {
        match items.iter_mut().find(|(k, _)| *k == item) {
            Some((_, have)) => *have = n.max(*have),
            None => items.push((item, n)),
        }
    }
    Some((at, items))
}

impl Bot {
    /// 发下 `from` 之前的成品，返回该从第几个里程碑做起。
    pub fn start_from(&mut self, goals: &[Goal], from: &str) -> Result<usize, Stuck> {
        let (at, items) = owed(goals, from).ok_or_else(|| format!("没有里程碑“{from}”"))?;
        // 靠后时代的东西一个背包装不下：工具先发，其余从最近的里程碑往前发，并留出做箱子空位。
        let mut items: Vec<_> = items
            .into_iter()
            .map(|(k, n)| {
                let tool = self
                    .items
                    .id(k)
                    .is_some_and(|i| self.items.get(i).tool.is_some());
                (k, n, tool)
            })
            .collect();
        items.sort_by_key(|(_, _, tool)| !tool);
        self.run_line("/cheats on".into())?;
        let mut left = Vec::new();
        for (item, n, tool) in items {
            if !should_give_head_start(tool, self.room(), FREE_SLOTS) {
                left.push(item);
                continue;
            }
            let seen = self.link.net.inventories;
            match self.run_line(format!("/give {item} {n}")) {
                Err(e) if e.contains("NoSpace") || e.contains("背包") => left.push(item),
                other => {
                    other?;
                    for _ in 0..20 {
                        if self.link.net.inventories != seen {
                            break;
                        }
                        self.raw_frame(&FrameInput::default(), DT);
                    }
                }
            }
        }
        if !left.is_empty() {
            eprintln!("背包装不下或需留空位，没发：{}", left.join("、"));
        }
        // 背包随指令下发，多走几帧装好。
        for _ in 0..20 {
            self.tick(FrameInput::default());
        }
        self.diary = Default::default();
        eprintln!("成品开局：已发下“{from}”之前的东西");
        Ok(at)
    }

    /// 走房主指令把难度调成和平：敌对生物不刷。只用来分开验证配方、机器和路线。
    pub fn peaceful(&mut self) -> Result<(), Stuck> {
        self.run_line("/cheats on".into())?;
        self.run_line("/difficulty peaceful".into())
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

    /// 发一行房主指令。
    pub(crate) fn cheat(&mut self, line: String) -> Result<(), Stuck> {
        self.run_line("/cheats on".into())?;
        self.run_line(line)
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
    use super::{owed, should_give_head_start, FREE_SLOTS};
    use crate::goals::GOALS;

    #[test]
    fn owed_covers_only_the_milestones_before() {
        let (at, items) = owed(GOALS, "铜锭").expect("milestone exists");
        assert_eq!(GOALS[at].name, "铜锭");
        assert!(items.contains(&("furnace", 1)));
        assert!(!items.iter().any(|(k, _)| *k == "copper_ingot"));
        // 靠后里程碑的东西排在前面。
        let pos = |key: &str| items.iter().position(|(k, _)| *k == key);
        assert!(pos("furnace") < pos("workbench"));
        assert!(owed(GOALS, "没有这一步").is_none());
    }

    #[test]
    fn head_start_reserves_free_slots_for_non_tools() {
        assert!(should_give_head_start(true, 0, FREE_SLOTS));
        assert!(should_give_head_start(true, FREE_SLOTS, FREE_SLOTS));
        assert!(should_give_head_start(false, FREE_SLOTS + 1, FREE_SLOTS));
        assert!(!should_give_head_start(false, FREE_SLOTS, FREE_SLOTS));
        assert!(!should_give_head_start(false, 1, FREE_SLOTS));
    }
}
