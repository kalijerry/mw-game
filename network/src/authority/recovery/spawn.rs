//! 入场响应中的落点、恢复相对速度解析与末尾可选字段编解码。
use crate::authority::{presence, spawn, state::AuthorityState};
use anyhow::{ensure, Result};
use mw_session::PlayerId;

/// 为入场响应确定落点与恢复相对速度（主世界无附着且净空时带出已存速度）。
pub(super) fn resolve_spawn_motion(
    st: &AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
) -> Result<([f64; 3], [f32; 3])> {
    if let Some(feet) = st.player_feet(player) {
        return Ok((feet, st.player_rel_vel(player)));
    }
    if let Some(saved) = st
        .decks
        .saved_players
        .get(&player)
        .filter(|s| s.dim == st.route.cur_dim.as_str() && s.aboard.is_none())
        .filter(|s| presence::clear(st, ticket, s.feet, s.feet))
    {
        return Ok((saved.feet, saved.rel_vel));
    }
    Ok((spawn::landing_feet(st, ticket)?, [0.0; 3]))
}

/// 解码 `MWJ1` 末尾可选的 `sim_distance: u8` 与恢复相对速度 `3×f32`。
pub(super) fn decode_spawn_tail(tail: &[u8], view_radius: u8) -> Result<(u8, [f32; 3])> {
    ensure!(matches!(tail.len(), 0 | 1 | 13), "trailing spawn bytes");
    let sim_distance = tail
        .first()
        .copied()
        .unwrap_or(view_radius)
        .clamp(1, view_radius);
    let vel = if tail.len() == 13 {
        let out = [
            f32::from_le_bytes(tail[1..5].try_into()?),
            f32::from_le_bytes(tail[5..9].try_into()?),
            f32::from_le_bytes(tail[9..13].try_into()?),
        ];
        ensure!(
            out.iter()
                .all(|v| v.is_finite() && v.abs() <= mw_wire::MAX_REL_SPEED),
            "invalid spawn vel"
        );
        out
    } else {
        [0.0; 3]
    };
    Ok((sim_distance, vel))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tail_with(sim: u8, vel: [f32; 3]) -> Vec<u8> {
        let mut out = vec![sim];
        for v in vel {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    #[test]
    fn decode_spawn_tail_checks_len_finite_and_speed_limit() {
        assert_eq!(decode_spawn_tail(&[], 8).unwrap(), (8, [0.0; 3]));
        assert_eq!(decode_spawn_tail(&[4], 8).unwrap(), (4, [0.0; 3]));
        let good = [3.5, -5.0, mw_wire::MAX_REL_SPEED];
        assert_eq!(
            decode_spawn_tail(&tail_with(6, good), 8).unwrap(),
            (6, good)
        );
        assert!(decode_spawn_tail(&[1, 2], 8).is_err());
        for bad in [
            [f32::NAN, 0.0, 0.0],
            [f32::INFINITY, 0.0, 0.0],
            [0.0, f32::NEG_INFINITY, 0.0],
            [mw_wire::MAX_REL_SPEED + 1.0, 0.0, 0.0],
            [0.0, -(mw_wire::MAX_REL_SPEED + 1.0), 0.0],
        ] {
            assert!(
                decode_spawn_tail(&tail_with(6, bad), 8).is_err(),
                "expected rejection for {bad:?}"
            );
        }
    }
}
