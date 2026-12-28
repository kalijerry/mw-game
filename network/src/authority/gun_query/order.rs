//! 炮令固定长度编码。只上传座圈、操作和必要参数，弹道与落点由服务端产生。

use super::super::AuthorityCommand;
use crate::cells;
use anyhow::{bail, ensure, Result};
use mw_gun_deck::{GunAction, GunOrder};

pub(in crate::authority) const TAG: u8 = 35;

pub(in crate::authority) fn encode(order: &GunOrder) -> Vec<u8> {
    let mut out = vec![TAG];
    out.extend(order.space.to_le_bytes());
    cells::put(&mut out, order.ring);
    match order.action {
        GunAction::Aim { yaw, pitch } => {
            out.push(0);
            out.extend(yaw.to_le_bytes());
            out.extend(pitch.to_le_bytes());
        }
        GunAction::Load { he } => out.extend([1, u8::from(he)]),
        GunAction::Unload => out.push(2),
        GunAction::Fire => out.push(3),
    }
    out
}

pub(in crate::authority) fn decode(input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() > 4 + cells::BYTES, "short gun order");
    let space = u32::from_le_bytes(input[..4].try_into()?);
    let (ring, tail) = cells::split(&input[4..])?;
    let action = match tail {
        [0, angles @ ..] if angles.len() == 8 => GunAction::Aim {
            yaw: i32::from_le_bytes(angles[..4].try_into()?),
            pitch: i32::from_le_bytes(angles[4..].try_into()?),
        },
        [1, he @ 0..=1] => GunAction::Load { he: *he == 1 },
        [2] => GunAction::Unload,
        [3] => GunAction::Fire,
        _ => bail!("bad gun order"),
    };
    Ok(AuthorityCommand::Gun(GunOrder {
        space,
        ring,
        action,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::Coord;

    #[test]
    fn orders_are_canonical_and_keep_full_coordinates() -> Result<()> {
        for action in [
            GunAction::Aim {
                yaw: -18000,
                pitch: 2200,
            },
            GunAction::Load { he: false },
            GunAction::Load { he: true },
            GunAction::Unload,
            GunAction::Fire,
        ] {
            let cmd = AuthorityCommand::Gun(GunOrder {
                space: 23,
                ring: [Coord::MIN, 13, Coord::MAX],
                action,
            });
            let mut bytes = cmd.encode()?;
            assert_eq!(AuthorityCommand::decode(&bytes)?, cmd);
            assert!(AuthorityCommand::decode(&bytes[..bytes.len() - 1]).is_err());
            bytes.push(0);
            assert!(AuthorityCommand::decode(&bytes).is_err());
            bytes.truncate(5 + cells::BYTES);
            bytes.extend([1, 2]);
            assert!(AuthorityCommand::decode(&bytes).is_err());
        }
        Ok(())
    }
}
