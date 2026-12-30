//! 格式化一次投料中目标、命中、回执与服务端状态的对应关系。

use crate::bot::{Bot, Stuck};
use crate::link::FeedReceipt;
use mw_play::MachineWindow;
use mw_world::{BlockPos, Coord};
use std::fmt::{self, Display, Formatter};

pub(super) struct FeedReport<'a> {
    name: String,
    at: BlockPos,
    pub(super) player: BlockPos,
    pub(super) hit: Option<[Coord; 3]>,
    pub(super) opened: Option<BlockPos>,
    key: &'a str,
    want: u32,
    pub(super) before: u32,
    pub(super) after: u32,
    window_before: Option<MachineWindow>,
    pub(super) window_after: Option<MachineWindow>,
    pub(super) receipt: FeedReceipt,
    pub(super) problem: Option<Stuck>,
}

impl<'a> FeedReport<'a> {
    pub(super) fn new(bot: &mut Bot, at: BlockPos, key: &'a str, want: u32) -> Self {
        let window_before = bot.window(at);
        Self {
            name: bot.name(at).to_owned(),
            at,
            player: bot.cell(),
            hit: None,
            opened: None,
            key,
            want,
            before: bot.have(key),
            after: 0,
            window_before,
            window_after: None,
            receipt: FeedReceipt::NotClicked,
            problem: None,
        }
    }

    fn reached_target(&self) -> bool {
        self.hit == Some([self.at.x, self.at.y, self.at.z]) && self.opened == Some(self.at)
    }

    pub(super) fn transferred(&self) -> u32 {
        if self.problem.is_none()
            && self.reached_target()
            && matches!(self.receipt, FeedReceipt::Accepted(_))
        {
            self.before.saturating_sub(self.after)
        } else {
            0
        }
    }

    pub(super) fn can_keep_partial(&self) -> bool {
        self.problem.is_none()
            && self.reached_target()
            && self.before == self.after
            && matches!(
                self.receipt,
                FeedReceipt::NoCommand | FeedReceipt::Accepted(_) | FeedReceipt::Rejected(_, _)
            )
    }
}

impl Display for FeedReport<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let key = self.key;
        let put = self.transferred();
        if let Some(problem) = &self.problem {
            write!(f, "{problem}；")?;
        } else if self.before == 0 {
            write!(f, "未持有原料 {key}，无法投料；")?;
        } else if self.hit.is_some() && self.hit != Some([self.at.x, self.at.y, self.at.z]) {
            write!(f, "投料目标偏移；")?;
        } else if self.hit.is_none() {
            write!(f, "投料点击没有命中；")?;
        } else if !matches!(self.receipt, FeedReceipt::Accepted(_)) {
            write!(f, "投料未确认；")?;
        } else if put == 0 {
            write!(f, "{} 不收 {key}：交互后背包未减少；", self.name)?;
        } else {
            write!(f, "投料成功 {key} ×{put}；")?;
        }

        let position = |p: BlockPos| [p.x, p.y, p.z];
        let pos = position(self.at);
        let player = position(self.player);
        let hit = self.hit;
        let opened = self.opened.map(position);
        write!(
            f,
            "机器 {} {pos:?}，玩家 {player:?}，实际命中 {hit:?}，交互目标 {opened:?}，需要 {key} ×{}，背包 {}->{}，回执 {}",
            self.name, self.want, self.before, self.after, self.receipt
        )?;
        f.write_str("；交互前")?;
        write_window(f, self.window_before.as_ref())?;
        f.write_str("；交互后")?;
        write_window(f, self.window_after.as_ref())
    }
}

fn write_window(f: &mut Formatter<'_>, window: Option<&MachineWindow>) -> fmt::Result {
    let Some(w) = window else {
        return f.write_str("未取得机器窗口");
    };
    let product = w
        .choice
        .and_then(|id| w.recipes.iter().find(|r| r.id == id))
        .map(|r| &r.outputs);
    write!(
        f,
        "配方 {:?}（{product:?}），输入槽 {:?}，成品格 {:?}，停工码 {}",
        w.choice, w.inputs, w.outputs, w.reason
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(before: u32, hit: Option<[Coord; 3]>, receipt: FeedReceipt) -> FeedReport<'static> {
        FeedReport {
            name: "base:assembler".into(),
            at: BlockPos::new(21, 76, -273),
            player: BlockPos::new(20, 76, -274),
            hit,
            opened: hit.map(|[x, y, z]| BlockPos::new(x, y, z)),
            key: "gear",
            want: 2,
            before,
            after: before,
            window_before: None,
            window_after: None,
            receipt,
            problem: None,
        }
    }

    #[test]
    fn distinguishes_missing_item_from_unchanged_after_ack() {
        let missing = sample(0, None, FeedReceipt::NotClicked).to_string();
        assert!(missing.contains("未持有原料 gear"), "{missing}");
        assert!(
            missing.contains("base:assembler [21, 76, -273]"),
            "{missing}"
        );
        assert!(missing.contains("玩家 [20, 76, -274]"), "{missing}");

        let unchanged = sample(
            2,
            Some([21, 76, -273]),
            FeedReceipt::Accepted(mw_net::PredictionId(1.try_into().unwrap())),
        )
        .to_string();
        assert!(unchanged.contains("交互后背包未减少"), "{unchanged}");
        assert!(unchanged.contains("背包 2->2"), "{unchanged}");
        assert!(unchanged.contains("命令 1 已确认"), "{unchanged}");
    }

    #[test]
    fn distinguishes_missing_ack_from_a_target_mismatch() {
        let missed = sample(2, Some([20, 76, -273]), FeedReceipt::NoQuery).to_string();
        assert!(missed.contains("投料目标偏移"), "{missed}");
        assert!(missed.contains("实际命中 Some([20, 76, -273])"), "{missed}");

        let waiting = sample(
            2,
            Some([21, 76, -273]),
            FeedReceipt::Pending(mw_net::PredictionId(1.try_into().unwrap())),
        )
        .to_string();
        assert!(waiting.contains("未收到服务端回执"), "{waiting}");
        assert!(!waiting.contains("交互后背包未减少"), "{waiting}");
    }
}
