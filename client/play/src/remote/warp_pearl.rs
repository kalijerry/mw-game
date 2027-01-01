//! 联机/单机统一的手持跃迁珍珠右键投掷入口：复用 `RemoteCmd::Intent`，零线协议改动。

use super::RemoteCmd;
use crate::survival::Survival;
use crate::VoxelGame;
use mw_player::mobility::WARP_PEARL_ITEM_KEY;
use mw_player::FrameInput;

/// 跃迁珍珠意图系统名（与服务端 `authority::state::warp_pearl::SYSTEM` 一致）。
const SYSTEM: &str = "mobility";
/// 跃迁珍珠投掷意图动词（与服务端 `authority::state::warp_pearl::VERB_THROW` 一致）。
const VERB_THROW: &str = "throw_warp_pearl";

impl VoxelGame {
    /// 本帧右键且手持跃迁珍珠时发送投掷意图（沿当前视线方向）。
    pub(crate) fn pick_remote_warp_pearl(
        &mut self,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
    ) {
        let Some(s) = survival.filter(|_| input.use_pressed) else {
            return;
        };
        let Some(held) = s.inv.held() else {
            return;
        };
        if s.items.get(held.item).key != WARP_PEARL_ITEM_KEY {
            return;
        }
        let dir = self
            .player()
            .look
            .direction()
            .to_array()
            .map(|v| (f64::from(v) * 1_000.0).round() as i32);
        self.push_remote_use(RemoteCmd::Intent {
            system: SYSTEM.into(),
            verb: VERB_THROW.into(),
            arg: format!("{},{},{}", dir[0], dir[1], dir[2]),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::remote;
    use super::*;
    use crate::survival::Mode;
    use mw_items::{ItemRegistry, ItemStack, PlayerInv};

    #[test]
    fn right_click_with_warp_pearl_emits_mobility_intent_only_for_pearl() {
        let mut game = remote();
        let items = ItemRegistry::from_json(
            r#"{"items":[
                {"key":"warp_pearl","name":"跃迁珍珠","category":"tool","max_stack":16},
                {"key":"stone","name":"石头","category":"block"}
            ]}"#,
        )
        .unwrap();
        let mut inv = PlayerInv::new();
        inv.inv
            .set(0, Some(ItemStack::new(items.id("warp_pearl").unwrap(), 4)));
        let click = FrameInput {
            use_pressed: true,
            ..Default::default()
        };
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.pick_remote_warp_pearl(&FrameInput::default(), Some(&s));
        assert!(game.remote_use_cmds().is_empty(), "没按右键不投掷");
        game.pick_remote_warp_pearl(&click, Some(&s));
        let cmds = game.remote_use_cmds();
        assert_eq!(cmds.len(), 1);
        match &cmds[0] {
            RemoteCmd::Intent { system, verb, arg } => {
                assert_eq!(system, "mobility");
                assert_eq!(verb, "throw_warp_pearl");
                let parts: Vec<i32> = arg.split(',').map(|p| p.parse().unwrap()).collect();
                assert_eq!(parts.len(), 3);
                assert!(parts != [0, 0, 0]);
            }
            other => panic!("unexpected cmd: {other:?}"),
        }
        s.inv
            .inv
            .set(0, Some(ItemStack::new(items.id("stone").unwrap(), 1)));
        game.pick_remote_warp_pearl(&click, Some(&s));
        assert!(game.remote_use_cmds().is_empty(), "非跃迁珍珠不发投掷意图");
    }
}
