//! 右键放下的万象仪：拿着核心是插入，拿着别的物品是复制样本，空手潜行取出核心。
//! 空手不潜行仍是换电压档。能不能做由服务端裁定。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{FrameInput, FrameOutput as PlayerOutput, UseAction};
use mw_sandbox::omni::OMNI_BLOCK;
use mw_world::{BlockPos, BlockRegistry};

/// 手上的物品键和是否潜行，决定发哪个动词；`None` 表示照常处理。
fn verb(held: Option<&str>, sneak: bool) -> Option<&'static str> {
    match held {
        Some(key) if mw_omni::is_core(key) => Some("insert"),
        Some(_) if !sneak => Some("copy"),
        None if sneak => Some("remove"),
        _ => None,
    }
}

impl VoxelGame {
    /// 返回这次右键是否被万象仪接走。
    pub(crate) fn pick_remote_omni(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let (Some(hit), Some(s)) = (out.target, survival) else {
            return false;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let id = self.block(at);
        let def = id.and_then(|id| self.registry.def(id));
        if def.is_none_or(|d| d.name != OMNI_BLOCK) {
            return false;
        }
        let held = s.inv.held().map(|h| s.items.get(h.item).key.as_str());
        let Some(verb) = verb(held, input.movement.sneak) else {
            return false;
        };
        // 按住右键不能落到开机器那条路上换了档。
        let using = matches!(out.action, Some(UseAction::Use(_)));
        if input.use_pressed {
            self.push_remote_use(RemoteCmd::Intent {
                system: "omni".into(),
                verb: verb.into(),
                arg: format!("{} {} {}", at.x, at.y, at.z),
            });
        }
        input.use_pressed || using
    }
}

#[cfg(test)]
mod tests {
    use super::verb;

    #[test]
    fn only_an_empty_upright_hand_still_steps_the_tier() {
        assert_eq!(verb(None, false), None);
        assert_eq!(verb(None, true), Some("remove"));
        assert_eq!(verb(Some(mw_omni::CORES[0]), false), Some("insert"));
        assert_eq!(verb(Some("iron_ingot"), false), Some("copy"));
        assert_eq!(verb(Some("iron_ingot"), true), None);
    }
}
