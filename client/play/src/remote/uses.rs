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

/// 右键由服务端的远行规则裁决的方块。
fn voyage_block(name: &str) -> bool {
    use mw_voyage::capsule::{Ship, BEACON};
    name == BEACON
        || name == mw_voyage::structures::CARGO_CONSOLE
        || Ship::of_console(name).is_some()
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

    /// 手持遗迹指南针右键、点着的不是可交互方块：问服务端最近遗迹的方位。
    pub(crate) fn pick_remote_compass(
        &mut self,
        use_pressed: bool,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if !use_pressed
            || matches!(action, Some(UseAction::Use(_)))
            || held.is_none_or(|d| d.key != "ruin_compass")
        {
            return false;
        }
        let feet = cell_at(self.player.body.pos).to_array();
        self.push_remote_use(RemoteCmd::ToolUse { pos: feet });
        true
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

    /// 手持食物按住右键，按该食物的进食时长累计满后发一次 `Eat`。饱腹不同步到本机，
    /// 吃不吃得下由服务端判定，被拒的原因由宿主提示。创造模式不吃。
    pub(crate) fn tick_remote_eating(
        &mut self,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
        ms: u32,
    ) {
        let food = survival
            .filter(|s| s.mode == Mode::Survival)
            .and_then(|s| {
                let held = s.inv.held()?;
                let f = s.items.get(held.item).food.as_ref()?;
                Some((held.item, s.inv.selected, f.eat_duration_ms()))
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

    /// 服务端下发的体征、饮食与可选受击同步行：
    /// 首行 `生命 氧气毫秒`，第二行饮食记录，后续可选 `hurt ...` 行。
    pub fn apply_remote_status(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let mut lines = text.lines();
        let vitals = lines.next().unwrap_or("");
        let mut diet = "";
        let mut hurts = Vec::new();
        for line in lines {
            if let Some(parsed) = parse_remote_hurt(line) {
                hurts.push(parsed);
            } else if diet.is_empty() && !line.trim().is_empty() {
                diet = line;
            }
        }
        let now = self.dim.simulation.now_ms();
        let before = self.vitals_view().health;
        self.life.dom.restore_vitals(vitals, now);
        self.life.dom.restore_diet(diet);
        let after = self.vitals_view().health;
        if !self.fx.vitals_synced {
            self.fx.vitals_synced = true;
            if let Some(max_seq) = hurts.iter().map(|h| h.seq).max() {
                self.fx.remote_hurt_seq = self.fx.remote_hurt_seq.max(max_seq);
            }
            self.fx.last_health = Some(after);
            return;
        }
        let mut applied_new = false;
        for h in &hurts {
            if h.seq <= self.fx.remote_hurt_seq {
                continue;
            }
            self.fx.remote_hurt_seq = h.seq;
            applied_new = true;
            if !self.vitals_view().dead && h.knockback_mm_s != [0; 3] {
                let kb = glam::Vec3::from_array(h.knockback_mm_s.map(|v| v as f32 / 1_000.0));
                crate::physics_host::blast::settle::apply_player_knockback(
                    &mut self.player.body.vel,
                    kb,
                );
            }
            if h.source == "mob" {
                self.nearest_mob_strikes();
            }
            if h.amount > 0 {
                self.fx.remote_hurts.push((h.amount, h.from));
            }
        }
        if applied_new {
            self.fx.last_health = Some(after);
        } else if hurts.is_empty() && after < before {
            self.nearest_mob_strikes();
        }
    }

    /// 服务端通知本玩家死亡：给界面一份与单机相同的死亡记录。
    ///
    /// 位置取本机当前位置（以服务端上报为准）。
    pub fn remote_death(&mut self, relic: Option<[Coord; 3]>, cause: DamageSource) -> Death {
        self.mark_remote_dead();
        Death {
            at: self.player.body.pos,
            source: cause,
            relic: relic.map(|p| BlockPos::new(p[0], p[1], p[2])),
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

/// 解析 `hurt <seq> <source> <amount> <vx> <vy> <vz> <has_from> <fx> <fy> <fz>`。
fn parse_remote_hurt(line: &str) -> Option<RemoteHurt<'_>> {
    let mut it = line.split_whitespace();
    if it.next()? != "hurt" {
        return None;
    }
    let seq = it.next()?.parse::<u64>().ok()?;
    let source = it.next()?;
    let amount = it.next()?.parse::<u32>().ok()?;
    let vx = it.next()?.parse::<i32>().ok()?;
    let vy = it.next()?.parse::<i32>().ok()?;
    let vz = it.next()?.parse::<i32>().ok()?;
    let has_from = it.next()?.parse::<u8>().ok()?;
    let fx = it.next()?.parse::<i64>().ok()?;
    let fy = it.next()?.parse::<i64>().ok()?;
    let fz = it.next()?.parse::<i64>().ok()?;
    let from = (has_from != 0).then_some([
        fx as f64 / 1_000.0,
        fy as f64 / 1_000.0,
        fz as f64 / 1_000.0,
    ]);
    Some(RemoteHurt {
        seq,
        source,
        amount,
        knockback_mm_s: [vx, vy, vz],
        from,
    })
}
