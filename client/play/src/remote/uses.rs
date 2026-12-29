//! 联机使用类操作的决策：右键门与床、按住右键吃东西与死亡通知。
//!
//! 本机不预测这些操作的结果：门、床与食物都由服务端裁决，回来的区块与背包快照覆盖本机画面。
//! 这里只判断“玩家做了什么”，把 [`RemoteCmd`] 攒在同步状态里，由宿主取走再发出。

use super::RemoteCmd;
use crate::doors::DoorIds;
use crate::survival::{Mode, Survival};
use crate::{Death, VoxelGame};
use mw_player::cell_at;
use mw_player::{FrameInput, UseAction};
use mw_sandbox::opening::rest_spots;
use mw_vitals::DamageSource;
use mw_world::{BlockPos, BlockRegistry, Coord};
mod apply_remote_status;

/// 右键由服务端的远行规则裁决的方块。
fn voyage_block(name: &str) -> bool {
    use mw_voyage::capsule::{Ship, BEACON};
    name == BEACON
        || name == mw_voyage::structures::CARGO_CONSOLE
        || Ship::of_console(name).is_some()
        || mw_voyage::reef::is_cluster(name)
        || name == mw_voyage::outpost::CONSOLE
}

impl VoxelGame {
    pub(crate) fn push_remote_use(&mut self, cmd: RemoteCmd) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.uses.push(cmd);
        }
    }

    /// 联机且已收到首份服务端背包时为真。
    pub(crate) fn remote_inv_ready(&self) -> bool {
        self.remote_edits
            .as_ref()
            .is_some_and(|edits| edits.sync.selected.is_some())
    }

    /// 右键点在门、床或状态方块上：门切换，床睡下，其余交服务端裁决。返回这次右键是否已有去处。
    pub(crate) fn pick_remote_use(&mut self, action: Option<UseAction>) -> bool {
        let Some(UseAction::Use(c)) = action else {
            return false;
        };
        let at = BlockPos::new(c.x, c.y, c.z);
        let Some(id) = self.block(at) else {
            return false;
        };
        #[cfg(feature = "factory")]
        if self.registry.lookup(mw_packs::GRINDSTONE) == Some(id) {
            // 手摇一次只送一次主手使用。服务端核对手里那一格并一次性返回全部产物。
            self.push_remote_use(RemoteCmd::ToolUse { pos: c.to_array() });
            return true;
        }
        let door = DoorIds::lookup(&*self.registry).and_then(|d| d.pair(at, id));
        let cmd = if let Some((lower, ..)) = door {
            RemoteCmd::Door {
                lower: [lower.x, lower.y, lower.z],
            }
        } else if self.registry.lookup(mw_ruins::CHEST_BLOCK) == Some(id) {
            // 第一次右键撬开封存的遗迹宝箱，之后它就是普通箱子。
            RemoteCmd::ToolUse {
                pos: [at.x, at.y, at.z],
            }
        } else if self.registry.lookup(mw_ruins::ARCHIVE_BLOCK) == Some(id) {
            // 种子只在服务端，档案内容由它读给本人。
            RemoteCmd::ToolUse {
                pos: [at.x, at.y, at.z],
            }
        } else if self
            .registry
            .def(id)
            .is_some_and(|d| mw_ruins::world_deep_ruins::door_block_level(&d.name).is_some())
        {
            // 遗迹封门只能用对应能级的切割工具打开，由服务端裁决。
            RemoteCmd::ToolUse {
                pos: [at.x, at.y, at.z],
            }
        } else if crate::beds::is_bed(&*self.registry, id) {
            RemoteCmd::Sleep {
                bed: [at.x, at.y, at.z],
            }
        } else if self.environment_view().is_night
            && self
                .registry
                .def(id)
                .is_some_and(|d| rest_spots().any(|name| name == d.name))
        {
            // 夜里右键篝火：没有床也能靠着它睡到天亮。
            RemoteCmd::Sleep {
                bed: [at.x, at.y, at.z],
            }
        } else if self.registry.def(id).is_some_and(|d| voyage_block(&d.name)) {
            // 远行舱控制台起航、返航信标回家、货运控制台清点钻机。
            RemoteCmd::ToolUse {
                pos: [at.x, at.y, at.z],
            }
        } else if self.registry.def(id).is_some_and(|d| {
            mw_mod_blocks::interactive(&d.name)
                || mw_sandbox::signal_names::is_note_block(&d.name)
                || mw_circuit::Piece::parse(&d.name)
                    .and_then(mw_circuit::activate)
                    .is_some()
        }) {
            RemoteCmd::Interact {
                pos: [at.x, at.y, at.z],
            }
        } else {
            return false;
        };
        self.push_remote_use(cmd);
        true
    }

    /// 手持遗迹指南针、便携存储盘、六厅引路图或门路重连器右键、点着的不是可交互方块：交给服务端。
    pub(crate) fn pick_remote_compass(
        &mut self,
        use_pressed: bool,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let key = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item).key.as_str()));
        if !use_pressed || matches!(action, Some(UseAction::Use(_))) {
            return false;
        }
        match key {
            Some("ruin_compass" | "vault_pocket_disk" | "realm_map") => {
                let feet = cell_at(self.player.body.pos).to_array();
                self.push_remote_use(RemoteCmd::ToolUse { pos: feet });
                true
            }
            Some("plot_door_relink") if self.player.body.crouching => {
                self.push_remote_use(RemoteCmd::Intent {
                    system: "realm_relink".into(),
                    verb: "return".into(),
                    arg: String::new(),
                });
                true
            }
            Some("plot_door_relink") => {
                let feet = cell_at(self.player.body.pos).to_array();
                self.push_remote_use(RemoteCmd::ToolUse { pos: feet });
                true
            }
            _ => false,
        }
    }

    /// 手持共鸣矿罗盘右键：读数在本机算，看的是已经收到的区块。
    #[cfg(feature = "vault")]
    pub(crate) fn pick_remote_ore_compass(
        &mut self,
        use_pressed: bool,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if !use_pressed
            || matches!(action, Some(UseAction::Use(_)))
            || held.is_none_or(|d| d.key != mw_vault_host::tools::ORE_COMPASS)
        {
            return false;
        }
        let world = self.dim.streamer.world();
        let line = crate::vault_tools::ore_compass(&self.registry, world, self.player.body.pos);
        notes.push(line);
        true
    }

    #[cfg(feature = "factory")]
    pub(crate) fn pick_remote_card(
        &mut self,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(UseAction::Use(c)) = action else {
            return false;
        };
        let pos = BlockPos::new(c.x, c.y, c.z);
        if self.vacuum_card_at(pos, survival).is_none() {
            return false;
        }
        self.push_remote_use(RemoteCmd::VacuumCard { pos: c.to_array() });
        true
    }

    /// 手持食物按住右键，按该食物的进食时长累计满后发一次 `Eat`。服务端同步来的饱食度和
    /// 饱和度都满时不读条（`always_edible` 除外）；最终能否吃下仍由服务端判定。创造模式不吃。
    pub(crate) fn tick_remote_eating(
        &mut self,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
        ms: u32,
    ) {
        let stuffed = self.life.dom.player_diet().stuffed();
        let food = survival
            .filter(|s| s.mode == Mode::Survival)
            .and_then(|s| {
                let held = s.inv.held()?;
                let f = s.items.get(held.item).food.as_ref()?;
                (f.always_edible || !stuffed)
                    .then(|| (held.item, s.inv.selected, f.eat_duration_ms()))
            })
            .filter(|_| input.use_held);
        let Some((item, slot, eat_ms)) = food else {
            self.life.hunger.reset_eating();
            return;
        };
        if self.life.hunger.hold_for(item, ms, eat_ms) {
            let slot = u16::try_from(slot).unwrap_or(u16::MAX);
            self.push_remote_use(RemoteCmd::Eat { slot });
        }
    }
}

/// 联机服务端状态文本中的一条瞬态受击同步记录。
struct RemoteHurt<'a> {
    seq: u64,
    source: &'a str,
    amount: u32,
    knockback_mm_s: [i32; 3],
    from: Option<[f64; 3]>,
}

#[cfg(test)]
mod tests {
    use super::super::tests::remote;
    use super::*;
    use mw_items::{ItemRegistry, ItemStack, PlayerInv};
    use mw_player::CellVec;

    #[test]
    fn realm_map_forwards_tool_use_unless_aimed_at_usable_block() {
        let mut game = remote();
        let items = ItemRegistry::from_json(
            r#"{"items":[{"key":"realm_map","name":"六厅引路图","category":"other"}]}"#,
        )
        .unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let map = items.id("realm_map").unwrap();
        inv.inv.set(0, Some(ItemStack::new(map, 1)));
        inv.select(0);
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let use_block = Some(UseAction::Use(CellVec::new(4, 3, 3)));
        assert!(!game.pick_remote_compass(true, use_block, Some(&s)));
        assert!(!game.pick_remote_compass(false, None, Some(&s)));
        assert!(game.pick_remote_compass(true, None, Some(&s)));
        assert!(matches!(
            game.remote_use_cmds().as_slice(),
            [RemoteCmd::ToolUse { .. }]
        ));
    }

    #[test]
    fn plot_door_relink_opens_or_returns_by_crouch() {
        let mut game = remote();
        let items = ItemRegistry::from_json(
            r#"{"items":[{"key":"plot_door_relink","name":"门路重连器","category":"other"}]}"#,
        )
        .unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let relink = items.id("plot_door_relink").unwrap();
        inv.inv.set(0, Some(ItemStack::new(relink, 1)));
        inv.select(0);
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        assert!(game.pick_remote_compass(true, None, Some(&s)));
        assert!(matches!(
            game.remote_use_cmds().as_slice(),
            [RemoteCmd::ToolUse { .. }]
        ));
        let mut game = remote();
        game.player.body.crouching = true;
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        assert!(game.pick_remote_compass(true, None, Some(&s)));
        assert!(matches!(
            game.remote_use_cmds().as_slice(),
            [RemoteCmd::Intent { system, verb, .. }]
                if system == "realm_relink" && verb == "return"
        ));
    }
}
