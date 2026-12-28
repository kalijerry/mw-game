//! 线路开关的准星读数：方块外形看不出合着还是断开，停电后逐区合闸要靠它认；
//! 两张有机组的电网之间还要看它等同期。

use crate::FactoryState;
use mw_machine::Tie;
use mw_world::BlockPos;

/// 首字节标记。
const TAG: u8 = b'W';

/// 一个线路开关现在的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchCard {
    /// 断开着。
    pub open: bool,
    /// 是分区开关：缺电持续几秒会自己跳开。
    pub breaker: bool,
    /// 断开着时，现在能不能合。
    pub tie: Tie,
}

impl SwitchCard {
    /// 这段字节是不是开关读数。
    pub fn is_switch(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG)
    }

    /// 编码为规范字节：标记、断开、分区、同期码、秒数（小端两字节）。
    pub fn encode(&self) -> Vec<u8> {
        let (code, seconds) = match self.tie {
            Tie::Free => (0, 0),
            Tie::Ready { seconds } => (1, seconds),
            Tie::Wait { seconds } => (2, seconds),
            Tie::TooFar => (3, 0),
        };
        let [lo, hi] = u16::try_from(seconds).unwrap_or(u16::MAX).to_le_bytes();
        let flags = [u8::from(self.open), u8::from(self.breaker)];
        vec![TAG, flags[0], flags[1], code, lo, hi]
    }

    /// 解码并拒绝错误标记、长度和取值。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let bad = || String::from("不是开关读数");
        let &[TAG, open @ 0..=1, breaker @ 0..=1, code, lo, hi] = bytes else {
            return Err(bad());
        };
        let seconds = u64::from(u16::from_le_bytes([lo, hi]));
        let tie = match code {
            0 => Tie::Free,
            1 => Tie::Ready { seconds },
            2 => Tie::Wait { seconds },
            3 => Tie::TooFar,
            _ => return Err(bad()),
        };
        Ok(Self {
            open: open == 1,
            breaker: breaker == 1,
            tie,
        })
    }
}

impl FactoryState {
    /// `pos` 处线路开关的读数；不是开关为 `None`。
    pub fn switch_card(&self, pos: BlockPos) -> Option<SwitchCard> {
        let factory = &self.industry.shop.factory;
        let cables = &factory.cables;
        let second = self.industry.now_ms() / 1000;
        cables.is_switch_at(pos).then(|| SwitchCard {
            open: cables.switch_open(pos),
            breaker: cables.is_breaker_at(pos),
            tie: factory.tie_at(pos, second),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_round_trips() {
        let ties = [
            Tie::Free,
            Tie::Ready { seconds: 3 },
            Tie::Wait { seconds: 80 },
            Tie::TooFar,
        ];
        for (open, breaker) in [(false, false), (true, false), (true, true)] {
            for tie in ties {
                let card = SwitchCard { open, breaker, tie };
                assert_eq!(SwitchCard::decode(&card.encode()), Ok(card));
            }
        }
        assert!(SwitchCard::decode(&[TAG, 2, 0, 0, 0, 0]).is_err());
    }
}
