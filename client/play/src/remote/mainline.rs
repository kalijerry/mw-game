//! 联机/进程内权威宿主下的底座四幕主线右手交互转发（见决策 0016）。
//!
//! 仅决定什么时候向权威服务端发送 `RemoteCmd::UseBlock { pos, face }`，
//! 裂隙门校验、定位计算、门座消耗与换维均由服务端 `authority::mainline` 裁决。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::game_edit::face_of;
use crate::survival::Survival;
use mw_player::{cell_at, FrameOutput as PlayerOutput, UseAction};
use mw_world::{BlockPos, BlockRegistry};

const BLOCK_RIFT_STONE: &str = "base:rift_stone";
const BLOCK_CINDER_PORTAL: &str = "base:cinder_portal";
const BLOCK_SANCTUM_PEDESTAL: &str = "base:sanctum_pedestal";
const BLOCK_SANCTUM_PORTAL: &str = "base:sanctum_portal";
const BLOCK_RETURN_PORTAL: &str = "base:return_portal";

const ITEM_RIFT_IGNITER: &str = "rift_igniter";
const ITEM_SANCTUM_LOCATOR: &str = "sanctum_locator";
const ITEM_SANCTUM_KEY: &str = "sanctum_key";

/// 若本次主手右键命中底座主线交互，返回应转发的 `(pos, face)`。
fn mainline_use_target(
    held_bare: Option<&str>,
    target_block: Option<&str>,
    hit_cell: Option<([mw_world::Coord; 3], u8)>,
    action_opens_block: bool,
    feet: [mw_world::Coord; 3],
) -> Option<([mw_world::Coord; 3], u8)> {
    let held_bare = held_bare.map(|k| k.strip_prefix("base:").unwrap_or(k));
    if held_bare == Some(ITEM_SANCTUM_LOCATOR) && !action_opens_block {
        return Some(hit_cell.unwrap_or((feet, 2)));
    }
    let (pos, face) = hit_cell?;
    if held_bare == Some(ITEM_RIFT_IGNITER) && target_block == Some(BLOCK_RIFT_STONE) {
        return Some((pos, face));
    }
    if held_bare == Some(ITEM_SANCTUM_KEY) && target_block == Some(BLOCK_SANCTUM_PEDESTAL) {
        return Some((pos, face));
    }
    if matches!(
        target_block,
        Some(BLOCK_CINDER_PORTAL | BLOCK_SANCTUM_PORTAL | BLOCK_RETURN_PORTAL)
    ) {
        return Some((pos, face));
    }
    None
}

impl VoxelGame {
    /// 转发底座四幕主线的右手交互命令（`rift_igniter`、`sanctum_locator`、`sanctum_key` 与三类传送门）。
    ///
    /// 返回 `true` 表示本次按键已被主线交互消费，不再继续走开窗或放方块分支。
    pub(crate) fn pick_remote_mainline(
        &mut self,
        use_pressed: bool,
        out: &PlayerOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        if !use_pressed {
            return false;
        }
        let held_key =
            survival.and_then(|s| s.inv.held().map(|st| s.items.get(st.item).key.as_str()));
        let held_bare = held_key.map(|k| k.strip_prefix("base:").unwrap_or(k));
        let hit_cell = out.target.and_then(|h| {
            let face = face_of(h.normal)?;
            Some((h.cell.to_array(), face))
        });
        let target_block = out.target.and_then(|h| {
            let id = self.block(BlockPos::new(h.cell.x, h.cell.y, h.cell.z))?;
            Some(self.registry.def(id)?.name.as_str())
        });
        let action_opens_block = matches!(out.action, Some(UseAction::Use(_)));
        let feet = cell_at(self.player.body.pos).to_array();
        let Some((pos, face)) =
            mainline_use_target(held_bare, target_block, hit_cell, action_opens_block, feet)
        else {
            return false;
        };
        self.push_remote_use(RemoteCmd::UseBlock { pos, face });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches_all_four_mainline_right_click_triggers() {
        let hit = Some(([10, 20, 30], 4));
        let feet = [1, 64, 2];

        assert_eq!(
            mainline_use_target(Some("sanctum_locator"), None, None, false, feet),
            Some((feet, 2))
        );
        assert_eq!(
            mainline_use_target(
                Some("base:sanctum_locator"),
                Some("base:stone"),
                hit,
                false,
                feet
            ),
            hit
        );
        assert_eq!(
            mainline_use_target(Some("sanctum_locator"), Some("base:chest"), hit, true, feet),
            None
        );
        assert_eq!(
            mainline_use_target(
                Some("rift_igniter"),
                Some("base:rift_stone"),
                hit,
                false,
                feet
            ),
            hit
        );
        assert_eq!(
            mainline_use_target(Some("rift_igniter"), Some("base:stone"), hit, false, feet),
            None
        );
        assert_eq!(
            mainline_use_target(
                Some("sanctum_key"),
                Some("base:sanctum_pedestal"),
                hit,
                true,
                feet
            ),
            hit
        );
        for portal in [
            "base:cinder_portal",
            "base:sanctum_portal",
            "base:return_portal",
        ] {
            assert_eq!(
                mainline_use_target(None, Some(portal), hit, false, feet),
                hit
            );
        }
    }

    #[test]
    fn base_actor_registry_includes_mainline_entities() {
        let built = crate::actors_reg::build_registry(&[]).expect("build base actor registry");
        let names: Vec<&str> = built.kinds.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"base:rift_sentinel"));
        assert!(names.contains(&"base:sanctum_warden"));
    }
}
