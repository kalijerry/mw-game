//! 工作站右键提交后落盘副作用与方块拆除清理辅助。

use crate::authority::command::AuthorityCommand;
use crate::authority::state::AuthorityState;
use mw_coord::Coord;
use mw_sandbox::brewing::BrewingStand;
use mw_sandbox::cauldron::Cauldron;
use mw_session::PlayerId;

/// 提交成功后才落盘的工作站副作用（确保校验或权限失败不脏写工作站）。
pub(in crate::authority) enum PostUse {
    /// 更新炼药台并发送聊天提示。
    Brewing {
        dim: String,
        pos: [Coord; 3],
        stand: BrewingStand,
        player: PlayerId,
        note: String,
    },
    /// 更新炼药锅并发送聊天提示。
    Cauldron {
        dim: String,
        pos: [Coord; 3],
        cauldron: Cauldron,
        player: PlayerId,
        note: String,
    },
    /// 雪球/鸡蛋投掷消耗提交后落地击退与鸡蛋孵化。
    Throw {
        player: PlayerId,
        kind: crate::authority::wildlife::ecology::ThrownKind,
        impact: [Coord; 3],
        hit_actor: Option<u64>,
        dir: [f64; 3],
    },
}

impl PostUse {
    /// 在玩家/地形差量已成功提交后应用工作站变更。
    pub(in crate::authority) fn apply(self, st: &mut AuthorityState) {
        match self {
            Self::Brewing {
                dim,
                pos,
                stand,
                player,
                note,
            } => {
                st.tools.brewing.stands.insert((dim, pos), stand);
                let _ = st.online.chat.tell(player, note);
            }
            Self::Cauldron {
                dim,
                pos,
                cauldron,
                player,
                note,
            } => {
                st.tools.cauldrons.cauldrons.insert((dim, pos), cauldron);
                let _ = st.online.chat.tell(player, note);
            }
            Self::Throw {
                player,
                kind,
                impact,
                hit_actor,
                dir,
            } => crate::authority::wildlife::ecology::apply_throw(
                st, player, kind, impact, hit_actor, dir,
            ),
        }
    }
}

/// 方块破坏提交成功后，清理对应坐标的炼药台与炼药锅记录。
pub(in crate::authority) fn on_break(st: &mut AuthorityState, cmd: &AuthorityCommand) {
    if let AuthorityCommand::Break { pos, .. } = *cmd {
        let key = (st.route.cur_dim.as_str().to_owned(), pos);
        st.tools.brewing.stands.remove(&key);
        st.tools.cauldrons.cauldrons.remove(&key);
    }
}
