//! 线路开关的准星读数：方块外形看不出合着还是断开，停电后逐区合闸要靠它认。

use crate::FactoryState;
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
}

impl SwitchCard {
    /// 这段字节是不是开关读数。
    pub fn is_switch(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG)
    }

    /// 编码为规范字节。
    pub fn encode(&self) -> Vec<u8> {
        vec![TAG, u8::from(self.open), u8::from(self.breaker)]
    }

    /// 解码并拒绝错误标记、长度和取值。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        match bytes {
            [TAG, open @ 0..=1, breaker @ 0..=1] => Ok(Self {
                open: *open == 1,
                breaker: *breaker == 1,
            }),
            _ => Err(String::from("不是开关读数")),
        }
    }
}

impl FactoryState {
    /// `pos` 处线路开关的读数；不是开关为 `None`。
    pub fn switch_card(&self, pos: BlockPos) -> Option<SwitchCard> {
        let cables = &self.industry.shop.factory.cables;
        cables.is_switch_at(pos).then(|| SwitchCard {
            open: cables.switch_open(pos),
            breaker: cables.is_breaker_at(pos),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_round_trips() {
        for open in [false, true] {
            for breaker in [false, true] {
                let card = SwitchCard { open, breaker };
                assert_eq!(SwitchCard::decode(&card.encode()), Ok(card));
            }
        }
        assert!(SwitchCard::decode(b"W\x02\x00").is_err());
    }
}
