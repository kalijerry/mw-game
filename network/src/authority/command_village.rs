//! 村民与流浪商人命令（编号 26）的编解码。

use super::command::AuthorityCommand;
use crate::cells;
use anyhow::{bail, ensure, Result};

/// 货单条目名（含批量后缀）的字节上限。
const MAX_OFFER: usize = 64;
/// 批量交易单次请求最大手数。
pub(super) const MAX_BATCH_LOTS: u32 = 64;
/// 货单条目名之前的字节数：操作、村民编号、位置。
const HEAD: usize = 9 + cells::BYTES;

/// 解析批量交易编码 `"<offer_id>:<lots>"`，拒绝空名、零手、越界与非法字符。
pub(super) fn parse_batch_offer(raw: &str) -> Result<(&str, u32)> {
    let (id, count_str) = raw
        .split_once(':')
        .ok_or_else(|| anyhow::anyhow!("bad batch offer syntax"))?;
    ensure!(
        !id.is_empty()
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
        "bad batch offer id"
    );
    let lots: u32 = count_str.parse()?;
    ensure!((1..=MAX_BATCH_LOTS).contains(&lots), "bad batch lots");
    Ok((id, lots))
}

impl AuthorityCommand {
    pub(super) fn encode_village(&self) -> Result<Vec<u8>> {
        let Self::Village {
            op,
            id,
            pos_mm,
            offer,
        } = self
        else {
            bail!("not a village command");
        };
        ensure!(offer.len() <= MAX_OFFER, "offer id too long");
        if *op == 3 {
            let _ = parse_batch_offer(offer)?;
        }
        let mut out = vec![26, *op];
        out.extend_from_slice(&id.to_le_bytes());
        cells::put(&mut out, *pos_mm);
        out.extend_from_slice(offer.as_bytes());
        Ok(out)
    }

    pub(super) fn decode_village(input: &[u8]) -> Result<Self> {
        ensure!(
            (HEAD..=HEAD + MAX_OFFER).contains(&input.len()) && input[0] <= 3,
            "bad village command"
        );
        let (pos_mm, offer) = cells::split(&input[9..])?;
        let offer = std::str::from_utf8(offer)?.to_owned();
        if input[0] == 3 {
            let _ = parse_batch_offer(&offer)?;
        }
        Ok(Self::Village {
            op: input[0],
            id: u64::from_le_bytes(input[1..9].try_into()?),
            pos_mm,
            offer,
        })
    }
}
