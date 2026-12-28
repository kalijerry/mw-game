//! 准星看探矿钻时下发的内容：探到多深、有没有矿根、各种矿石各多少格。

use crate::FactoryState;
use mw_world::{BlockPos, World};

const TAG: u8 = b'V';

/// 一台探矿钻现在探到的东西。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProbeCard {
    /// 有没有传动带着；没有时其余项为空。
    pub driven: bool,
    /// 探到地下第几层。
    pub layers: u32,
    /// 最浅的矿根在第几层；0 表示没有。
    pub root: u32,
    /// 那个矿根所在矿脉的主矿物品键；空串表示认不出。
    pub root_ore: String,
    /// 那个矿根架上批量钻机能不能出金。
    pub root_gold: bool,
    /// 矿石的物品键和格数。
    pub ores: Vec<(String, u32)>,
}

impl ProbeCard {
    /// 这段字节是不是探矿内容。
    pub fn is_probe(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG) && Self::decode(bytes).is_ok()
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![TAG, u8::from(self.driven)];
        out.extend(self.layers.to_le_bytes());
        out.extend(self.root.to_le_bytes());
        out.push(u8::from(self.root_gold));
        out.push(self.root_ore.len().min(255) as u8);
        out.extend(self.root_ore.bytes().take(255));
        out.push(self.ores.len().min(255) as u8);
        for (key, count) in self.ores.iter().take(255) {
            out.push(key.len().min(255) as u8);
            out.extend(key.bytes().take(255));
            out.extend(count.to_le_bytes());
        }
        out
    }

    /// 解码并拒绝错误标记、截断和多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let bad = || "不是探矿内容".to_owned();
        let mut rest = bytes;
        let mut take = |n: usize| {
            let (head, tail) = rest.split_at_checked(n).ok_or_else(bad)?;
            rest = tail;
            Ok::<_, String>(head)
        };
        let number = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if take(1)? != [TAG] {
            return Err(bad());
        }
        let driven = take(1)? == [1];
        let layers = number(take(4)?);
        let root = number(take(4)?);
        let root_gold = take(1)? == [1];
        let len = usize::from(take(1)?[0]);
        let root_ore = String::from_utf8(take(len)?.to_vec()).map_err(|_| bad())?;
        let mut ores = Vec::new();
        for _ in 0..take(1)?[0] {
            let len = usize::from(take(1)?[0]);
            let key = String::from_utf8(take(len)?.to_vec()).map_err(|_| bad())?;
            ores.push((key, number(take(4)?)));
        }
        rest.is_empty()
            .then_some(Self {
                driven,
                layers,
                root,
                root_ore,
                root_gold,
                ores,
            })
            .ok_or_else(bad)
    }
}

impl FactoryState {
    /// `pos` 处探矿钻的内容；那里不是探矿钻为 `None`。
    pub fn probe_card(&self, world: &World, pos: BlockPos) -> Option<ProbeCard> {
        let Some(survey) = self.industry.conveyor.probe(world, pos)? else {
            return Some(ProbeCard::default());
        };
        Some(ProbeCard {
            driven: true,
            layers: survey.layers,
            root: survey.root.unwrap_or(0),
            root_ore: survey.root_ore.unwrap_or_default().to_owned(),
            root_gold: survey.root_gold,
            ores: survey
                .ores
                .into_iter()
                .map(|(key, n)| (key.to_owned(), n))
                .collect(),
        })
    }
}
