//! 村民命令（编号 26）的编解码。

use super::command::AuthorityCommand;
use crate::cells;
use anyhow::{bail, ensure, Result};

/// 货单条目名的字节上限。
const MAX_OFFER: usize = 64;
/// 货单条目名之前的字节数：操作、村民编号、位置。
const HEAD: usize = 9 + cells::BYTES;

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
        let mut out = vec![26, *op];
        out.extend_from_slice(&id.to_le_bytes());
        cells::put(&mut out, *pos_mm);
        out.extend_from_slice(offer.as_bytes());
        Ok(out)
    }

    pub(super) fn decode_village(input: &[u8]) -> Result<Self> {
        ensure!(
            (HEAD..=HEAD + MAX_OFFER).contains(&input.len()) && input[0] <= 2,
            "bad village command"
        );
        let (pos_mm, offer) = cells::split(&input[9..])?;
        Ok(Self::Village {
            op: input[0],
            id: u64::from_le_bytes(input[1..9].try_into()?),
            pos_mm,
            offer: std::str::from_utf8(offer)?.to_owned(),
        })
    }
}
