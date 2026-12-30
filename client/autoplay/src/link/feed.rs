//! 跟踪一次机器投料右键所发出的工厂命令。

use super::Link;
use crate::station::INSERT;
use mw_net::PredictionId;
use mw_net_glue::Headless;
use mw_play::QuickCmd;
use mw_world::BlockPos;

/// 工厂命令编码：向发电机加燃料。
const FUEL: u8 = 1;

pub(crate) struct FeedClick {
    at: BlockPos,
    item: String,
    receipt: FeedReceipt,
}

pub(crate) enum FeedReceipt {
    NotClicked,
    NoQuery,
    NoReply,
    NoCommand,
    Disconnected,
    Pending(PredictionId),
    Accepted(PredictionId),
    Rejected(PredictionId, String),
}

impl FeedClick {
    pub(crate) fn new(at: BlockPos, item: &str) -> Self {
        Self {
            at,
            item: item.to_owned(),
            receipt: FeedReceipt::NoReply,
        }
    }

    pub(crate) fn finish(self, net: &mut Headless, opened: bool) -> FeedReceipt {
        match self.receipt {
            FeedReceipt::Pending(id) => match net.outcomes.remove(&id) {
                Some(Ok(())) => FeedReceipt::Accepted(id),
                Some(Err(e)) => FeedReceipt::Rejected(id, e),
                None => FeedReceipt::Pending(id),
            },
            FeedReceipt::NoReply if !opened => FeedReceipt::NoQuery,
            receipt => receipt,
        }
    }
}

impl Link {
    pub(super) fn note_feed_reply(&mut self, at: BlockPos, found: bool) {
        if let Some(click) = self.feed_click.as_mut().filter(|click| click.at == at) {
            if found && matches!(click.receipt, FeedReceipt::NoReply) {
                click.receipt = FeedReceipt::NoCommand;
            }
        }
    }

    pub(super) fn note_feed_command(
        &mut self,
        at: BlockPos,
        cmd: &QuickCmd,
        id: Option<PredictionId>,
    ) {
        if let Some(click) = self.feed_click.as_mut().filter(|click| click.at == at) {
            if matches!(cmd.kind, INSERT | FUEL) && click.item == cmd.item {
                click.receipt = id.map_or(FeedReceipt::Disconnected, FeedReceipt::Pending);
            }
        }
    }
}

impl std::fmt::Display for FeedReceipt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotClicked => f.write_str("未点击"),
            Self::NoQuery => f.write_str("点击未触发目标机器查询"),
            Self::NoReply => f.write_str("未取得目标机器内容"),
            Self::NoCommand => f.write_str("未生成投料命令"),
            Self::Disconnected => f.write_str("会话断开，未发出投料命令"),
            Self::Pending(id) => write!(f, "命令 {} 未收到服务端回执", id.0),
            Self::Accepted(id) => write!(f, "命令 {} 已确认", id.0),
            Self::Rejected(id, e) => write!(f, "命令 {} 被拒：{e}", id.0),
        }
    }
}
