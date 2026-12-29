//! 门铃：没有状态，服务端只把铃声转告给附近的其他在线玩家。按铃人本机自己已经响过。

use super::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 听得见的距离，格（待平衡）。
const RANGE: f64 = 16.0;
/// 同一人两次传出铃声的最短间隔，毫秒（待平衡）。
const REST_MS: u64 = 1000;

/// 每人或每座受控铜钟上次传出铃声的游戏时刻。
#[derive(Default)]
pub(super) struct Bells {
    by_player: BTreeMap<PlayerId, u64>,
    by_cell: BTreeMap<[Coord; 3], u64>,
}

impl Bells {
    /// 这一下要不要传出去。
    fn strike(&mut self, ringer: PlayerId, now: u64) -> bool {
        let rested = self
            .by_player
            .get(&ringer)
            .is_none_or(|&t| now.saturating_sub(t) >= REST_MS);
        if rested {
            self.by_player.insert(ringer, now);
        }
        rested
    }

    /// 信号驱动敲钟独立按位置限频，避免高频电路刷屏。
    fn strike_cell(&mut self, cell: [Coord; 3], now: u64) -> bool {
        let rested = self
            .by_cell
            .get(&cell)
            .is_none_or(|&t| now.saturating_sub(t) >= REST_MS);
        if rested {
            if self.by_cell.len() > 256 {
                self.by_cell
                    .retain(|_, &mut t| now.saturating_sub(t) < REST_MS);
            }
            self.by_cell.insert(cell, now);
        }
        rested
    }
}

/// `players` 里除按铃人外离 `bell` 那一格中心不超过听距的人。
fn hearers(
    bell: [Coord; 3],
    ringer: Option<PlayerId>,
    players: &[(PlayerId, [f64; 3])],
) -> Vec<PlayerId> {
    let center = bell.map(|v| v as f64 + 0.5);
    players
        .iter()
        .filter(|(id, feet)| {
            let far: f64 = (0..3).map(|i| (feet[i] - center[i]).powi(2)).sum();
            Some(*id) != ringer && far <= RANGE * RANGE
        })
        .map(|(id, _)| *id)
        .collect()
}

/// `ringer` 按响了 `pos` 处的门铃。
pub(super) fn ring(st: &mut AuthorityState, ringer: PlayerId, pos: [Coord; 3]) -> Result<()> {
    let now = st.world.now_ms();
    if !st.tools.bells.strike(ringer, now) {
        return Ok(());
    }
    let here = st.route.dims.current(ringer).dim;
    let mut players = st.online_feet();
    players.retain(|(id, _)| st.route.dims.current(*id).dim == here);
    for id in hearers(pos, Some(ringer), &players) {
        st.online.chat.tell(id, "附近的门铃响了：叮！".into())?;
    }
    Ok(())
}

/// 信号上升沿敲响 `pos` 处的铜钟或门铃，通知听距内的同维度在线玩家。
pub(in crate::authority) fn ring_from_signal(
    st: &mut AuthorityState,
    pos: [Coord; 3],
) -> Result<bool> {
    let now = st.world.now_ms();
    if !st.tools.bells.strike_cell(pos, now) {
        return Ok(false);
    }
    let here = st.route.cur_dim.clone();
    let mut players = st.online_feet();
    players.retain(|(id, _)| st.route.dims.current(*id).dim == here);
    for id in hearers(pos, None, &players) {
        st.online
            .chat
            .tell(id, "附近的铜钟被信号敲响：铛！".into())?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_nearby_others_hear_and_the_ringer_must_rest() {
        let p = PlayerId;
        // 铃在 (0,0,0)，中心 (0.5,0.5,0.5)：相距 16 听得见，16.5 听不见。
        let players = [
            (p(1), [0.5, 0.5, 0.5]),
            (p(2), [16.5, 0.5, 0.5]),
            (p(3), [17.0, 0.5, 0.5]),
        ];
        assert_eq!(hearers([0, 0, 0], Some(p(1)), &players), vec![p(2)]);
        let mut bells = Bells::default();
        assert!(bells.strike(p(1), 5000));
        assert!(!bells.strike(p(1), 5999));
        assert!(bells.strike(p(2), 5999));
        assert!(bells.strike(p(1), 6000));
        assert!(bells.strike_cell([0, 0, 0], 5000));
        assert!(!bells.strike_cell([0, 0, 0], 5500));
        assert!(bells.strike_cell([0, 0, 0], 6000));
    }
}
