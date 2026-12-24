//! 指向一只生物的命令的载荷：编号，挥击另带看到的位置。

use crate::authority::command::AuthorityCommand;
use crate::cells;
use anyhow::{ensure, Result};

pub(super) fn actor_cmd(tag: u8, actor_id: u64) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(9);
    out.push(tag);
    out.extend_from_slice(&actor_id.to_le_bytes());
    Ok(out)
}

/// 编号后面可以跟出手时看到的位置。
fn decode_attack(input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() >= 8, "bad actor command length");
    let (id, rest) = input.split_at(8);
    let actor_id = u64::from_le_bytes(id.try_into()?);
    let seen = match rest {
        [] => None,
        _ => Some(cells::only(rest)?),
    };
    Ok(AuthorityCommand::Attack { actor_id, seen })
}

pub(super) fn decode_actor(tag: u8, input: &[u8]) -> Result<AuthorityCommand> {
    if tag == 7 {
        return decode_attack(input);
    }
    ensure!(input.len() == 8, "bad actor command length");
    let actor_id = u64::from_le_bytes(input.try_into()?);
    Ok(match tag {
        9 => AuthorityCommand::FeedHound { actor_id },
        _ => AuthorityCommand::TendAnimal { actor_id },
    })
}
