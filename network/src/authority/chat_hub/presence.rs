//! 进出服务器向其他在线玩家播报。“在线”沿用体征推进的判定（位姿租约或最近活跃），
//! 所以断线要过活跃时限才报离开，短暂重连不刷屏。

use crate::authority::state::AuthorityState;
use mw_session::PlayerId;
use std::collections::BTreeSet;

impl AuthorityState {
    /// 与上一刻的在线名单比对，多出来的和少掉的各说一声。
    pub(in crate::authority) fn announce_presence(&mut self, online: &BTreeSet<u64>) {
        let came = online.difference(&self.online.announced).copied();
        let came = came.map(|p| (p, "进入了游戏"));
        let went = self.online.announced.difference(online).copied();
        let lines: Vec<_> = came.chain(went.map(|p| (p, "离开了游戏"))).collect();
        for (who, what) in lines {
            let name = self.grants.display_name(PlayerId(who));
            let name = name.unwrap_or_else(|| format!("玩家 #{who}"));
            for &other in online.iter().filter(|&&p| p != who) {
                let text = format!("{name} {what}");
                if let Err(e) = self.online.chat.tell(PlayerId(other), text) {
                    eprintln!("mw-network: presence notice skipped: {e:#}");
                }
            }
        }
        self.online.announced = online.clone();
    }
}

#[cfg(test)]
mod tests {
    use crate::authority::life_tick_tests::{host, run, P};
    use mw_mod_diet::Intensity;
    use mw_session::PlayerId;

    #[test]
    fn others_hear_a_player_come_and_go_and_the_player_does_not() {
        let mut st = host(Intensity::Standard, 20);
        let other = PlayerId(2);
        st.admit_player(other, None, [1.5, 1.0, 1.5], 0);
        let cfg = st.life.vitals.state.config().clone();
        let rec = mw_mod_vitals::VitalsRec::fresh(&cfg);
        st.life.vitals.state.insert(other.0, rec, 0);
        let diet = mw_mod_diet::PlayerDiet::new(Intensity::Standard);
        st.life.diets.state.insert(other.0, diet);
        run(&mut st, 250, 250);
        st.online.active_players.insert(other, 0);
        run(&mut st, 250, 250);
        st.online.active_players.remove(&other);
        run(&mut st, 250, 250);
        let heard = |who| st.online.chat.poll_since(who, 0, 16).messages;
        let lines: Vec<_> = heard(P).into_iter().map(|m| m.text).collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].ends_with("进入了游戏") && lines[1].ends_with("离开了游戏"));
        assert!(heard(other).iter().all(|m| !m.text.contains("#2")));
    }
}
