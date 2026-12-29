//! 炼药锅二进制编解码与染色护甲/旗帜漂洗规则。

use super::{Cauldron, CauldronContents, MAX_CAULDRON_LEVEL};
use crate::brewing_recipes::BrewBottle;

impl Cauldron {
    /// 确定性二进制编码。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![1]; // version
        out.extend_from_slice(&self.drip_acc_ms.to_le_bytes());
        match self.contents {
            CauldronContents::Empty => out.push(0),
            CauldronContents::Water { level } => out.extend([1, level]),
            CauldronContents::Lava => out.push(2),
            CauldronContents::PowderSnow { level } => out.extend([3, level]),
            CauldronContents::Potion { spec, level } => {
                let enc = spec.encode();
                out.extend([4, level, enc.len() as u8]);
                out.extend_from_slice(&enc);
            }
        }
        out
    }

    /// 解码 [`Self::encode`]；异常返回 `None`。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 6 || bytes[0] != 1 {
            return None;
        }
        let drip_acc_ms = u32::from_le_bytes(bytes[1..5].try_into().ok()?);
        let tail = &bytes[5..];
        let contents = match tail {
            [0] => CauldronContents::Empty,
            [1, l] if (1..=MAX_CAULDRON_LEVEL).contains(l) => CauldronContents::Water { level: *l },
            [2] => CauldronContents::Lava,
            [3, l] if (1..=MAX_CAULDRON_LEVEL).contains(l) => {
                CauldronContents::PowderSnow { level: *l }
            }
            [4, l, len, enc @ ..]
                if (1..=MAX_CAULDRON_LEVEL).contains(l) && enc.len() == usize::from(*len) =>
            {
                let spec = BrewBottle::decode(enc)?;
                CauldronContents::Potion { spec, level: *l }
            }
            _ => return None,
        };
        Some(Self {
            contents,
            drip_acc_ms,
        })
    }
}

/// 若物品键是可漂洗的染色护甲或旗帜，返回清洗后的无染色键。
pub fn washed_key(key: &str) -> Option<String> {
    let (prefix, short) = match key.strip_prefix("base:") {
        Some(s) => ("base:", s),
        None => ("", key),
    };
    if let Some(base) = short.strip_suffix("_dyed") {
        return Some(format!("{prefix}{base}"));
    }
    for color in [
        "white", "black", "red", "orange", "yellow", "green", "blue", "purple", "cyan", "pink",
    ] {
        let suffix = format!("_{color}");
        if let Some(base) = short.strip_suffix(&suffix) {
            if base.contains("banner") || base.contains("leather") || base.contains("armor") {
                return Some(format!("{prefix}{base}"));
            }
        }
    }
    None
}
