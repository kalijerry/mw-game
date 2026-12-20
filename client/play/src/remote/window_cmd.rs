//! 窗口格子操作翻成的动作请求，映射成联机命令。单机把动作交给 `mw-actions`，联机在这里改成线命令。

use super::RemoteCmd;
use crate::Action;

/// 清合成格在背包操作里的种类编号，与 `mw-actions` 的 `InvKind::GridClear` 一致。
const INV_GRID_CLEAR: u8 = 7;

impl RemoteCmd {
    /// 一条动作对应的联机命令；没有对应命令的动作返回 `None`。
    ///
    /// `aim` 是提交这一刻的视线，丢出的方向用它：窗口翻译层记录丢出时还不知道视线。
    pub fn from_action(action: Action, aim: [u16; 2]) -> Option<Self> {
        match action {
            Action::Inv(op) if op.kind == INV_GRID_CLEAR => Some(Self::GridClear),
            Action::Inv(op) => Some(Self::Inv {
                kind: op.kind,
                slot: op.slot,
                slot2: op.slot2,
                button: op.button,
            }),
            Action::Container { pos, op } => Some(Self::Container {
                pos,
                kind: op.kind,
                slot: op.slot,
                count: op.count,
            }),
            Action::Craft { dim, mode } => Some(Self::Craft { dim, mode }),
            Action::Throw { from, count, .. } => Some(Self::Throw { from, count, aim }),
            Action::Palette { item, button } => Some(Self::Palette { item, button }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ContainerOp, InvOp, FROM_CURSOR};

    const AIM: [u16; 2] = [11, 22];

    #[test]
    fn grid_clear_is_its_own_command_and_other_inv_ops_pass_through() {
        let clear = Action::Inv(InvOp {
            kind: 7,
            slot: 0,
            slot2: 0,
            button: 0,
        });
        assert_eq!(
            RemoteCmd::from_action(clear, AIM),
            Some(RemoteCmd::GridClear)
        );
        let click = Action::Inv(InvOp {
            kind: 0,
            slot: 3,
            slot2: 0,
            button: 1,
        });
        assert_eq!(
            RemoteCmd::from_action(click, AIM),
            Some(RemoteCmd::Inv {
                kind: 0,
                slot: 3,
                slot2: 0,
                button: 1
            })
        );
    }

    #[test]
    fn craft_palette_and_container_map_one_to_one() {
        let craft = Action::Craft { dim: 3, mode: 1 };
        assert_eq!(
            RemoteCmd::from_action(craft, AIM),
            Some(RemoteCmd::Craft { dim: 3, mode: 1 })
        );
        let palette = Action::Palette {
            item: 70_000,
            button: 2,
        };
        assert_eq!(
            RemoteCmd::from_action(palette, AIM),
            Some(RemoteCmd::Palette {
                item: 70_000,
                button: 2
            })
        );
        let boxed = Action::Container {
            pos: [1, 2, 3],
            op: ContainerOp {
                kind: 5,
                slot: 4,
                count: 9,
            },
        };
        assert_eq!(
            RemoteCmd::from_action(boxed, AIM),
            Some(RemoteCmd::Container {
                pos: [1, 2, 3],
                kind: 5,
                slot: 4,
                count: 9
            })
        );
    }

    #[test]
    fn throw_takes_the_aim_given_at_send_time() {
        let throw = Action::Throw {
            from: FROM_CURSOR,
            count: 5,
            aim: [0, 0],
        };
        assert_eq!(
            RemoteCmd::from_action(throw, AIM),
            Some(RemoteCmd::Throw {
                from: FROM_CURSOR,
                count: 5,
                aim: AIM
            })
        );
    }

    #[test]
    fn actions_without_a_wire_command_are_skipped() {
        let pickup = Action::Pickup { drop_id: 1 };
        assert_eq!(RemoteCmd::from_action(pickup, AIM), None);
    }
}
