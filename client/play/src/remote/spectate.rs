//! 旁观模式（穿墙飞行、滚轮调速、左键附身观察、禁止世界改动）与冒险模式预测门禁。

use crate::game::{FrameOutput, VoxelGame};
use crate::survival::{Hand, Mode, Survival};
use glam::{DVec3, Vec3};
use mw_player::{FrameInput, Hit, MiningEvent};
use mw_world::{BlockPos, BlockRegistry as _};

/// 旁观模式滚轮可调飞速档位（百分比）。
const SPECTATOR_SPEEDS: [u32; 10] = [25, 50, 75, 100, 125, 150, 200, 250, 300, 400];
/// 旁观左键附身实体的最大射线选取距离（格）。
const SPECTATE_REACH: f32 = 16.0;

impl VoxelGame {
    /// 服务端权威下发的当前玩家模式；尚未收到体征状态行时为 `None`。
    pub fn remote_mode(&self) -> Option<Mode> {
        self.life.remote_mode
    }

    /// 服务端权威下发的极限硬核世界标记。
    pub fn is_hardcore(&self) -> bool {
        self.life.hardcore
    }

    /// 本机玩家在当前会话中的稳定编号（取自最近一次铭刻/背包同步）。
    pub fn self_player_id(&self) -> Option<u64> {
        self.remote_enchant().map(|e| e.player)
    }

    /// 启用或关闭旁观穿墙飞行；启用时同时授予飞行并立即进入飞行状态。
    pub fn set_noclip(&mut self, on: bool) {
        self.player.body.noclip = on;
        if on {
            self.player.body.can_fly = true;
            self.player.body.flying = true;
            self.player.body.on_ground = false;
        } else {
            self.life.spectate_target = None;
            self.life.spectate_attack_was_held = false;
        }
    }

    /// 当前旁观滚轮飞速百分比（25..=400）。
    pub fn spectator_speed_pct(&self) -> u32 {
        self.life.spectator_speed_pct
    }

    /// 按滚轮格数调整旁观飞速档位（正数加速、负数减速），返回调整后的百分比。
    pub fn step_spectator_speed(&mut self, delta: i32) -> u32 {
        if delta == 0 {
            return self.life.spectator_speed_pct;
        }
        let idx = SPECTATOR_SPEEDS
            .iter()
            .position(|&p| p >= self.life.spectator_speed_pct)
            .unwrap_or(3) as isize;
        let next = (idx + delta as isize).clamp(0, (SPECTATOR_SPEEDS.len() - 1) as isize) as usize;
        let pct = SPECTATOR_SPEEDS[next];
        self.life.spectator_speed_pct = pct;
        let target = self.player.cfg.fly_speed * (pct as f32 / 100.0);
        self.player.cruise.set_speed(Some(target));
        pct
    }

    /// 清除当前旁观附身观察目标。
    pub fn clear_spectate(&mut self) {
        self.life.spectate_target = None;
    }

    /// 返回当前旁观附身观察实体的 `(眼位, 朝向, 种类名)`；未附身或目标失效时返回 `None`。
    pub fn spectate_view(&self) -> Option<(DVec3, Vec3, String)> {
        let id = self.life.spectate_target?;
        let life = self.remote_life.as_ref()?;
        let rec = life.records.get(&id)?;
        let spec = self.dim.actors.spec(rec.kind)?;
        let kind_name = self.dim.actors.kind_name(rec.kind)?.to_owned();
        let eye_h = f64::from(spec.height_mm) * 0.85 / 1_000.0;
        let pos = rec.pose.pos_mm.map(|v| v as f64 / 1_000.0);
        let eye = DVec3::new(pos[0], pos[1] + eye_h, pos[2]);
        let yaw = mw_transport::flip_yaw((rec.pose.yaw_mdeg as f32 / 1_000.0).to_radians());
        let (sy, cy) = yaw.sin_cos();
        let forward = Vec3::new(sy, 0.0, -cy).normalize_or_zero();
        Some((eye, forward, kind_name))
    }

    /// 当前附身观察目标的显示名称。
    pub fn spectate_target_name(&self) -> Option<String> {
        self.spectate_view().map(|(_, _, name)| name)
    }

    /// 选定快捷栏与手持方块；旁观模式下滚轮改为调速而不滚动快捷栏。
    pub(crate) fn select_remote_held(
        &mut self,
        input: &mut FrameInput,
        survival: Option<&mut Survival<'_>>,
        spectating: bool,
    ) -> (Option<mw_world::BlockId>, Hand) {
        let Some(s) = survival else {
            let block = self.hotbar.blocks[self.player.hotbar.selected()];
            return (Some(block), Hand::Main);
        };
        if let Some(slot) = input.slot_key.take() {
            self.player.hotbar.select(slot);
        }
        let scroll = std::mem::take(&mut input.scroll);
        if spectating {
            self.step_spectator_speed(-scroll);
        } else {
            self.player.hotbar.scroll(scroll);
        }
        s.inv.select(self.player.hotbar.selected());
        match s.placing(&self.bindings) {
            Some((b, h)) => (Some(b), h),
            None => (None, Hand::Main),
        }
    }

    /// 旁观帧尾：处理左键附身/潜行退出并屏蔽全部挖放/交互/攻击，只保留流式加载与观察画面。
    pub(crate) fn finish_spectator_frame(
        &mut self,
        input: &FrameInput,
        out: &mut mw_player::FrameOutput,
        notes: Vec<String>,
        dt: f32,
    ) -> (FrameOutput, bool) {
        let alive = !self.vitals_view().dead;
        let pressed = input.attack_held && !self.life.spectate_attack_was_held;
        self.life.spectate_attack_was_held = input.attack_held;
        if !alive || input.movement.sneak {
            self.life.spectate_target = None;
        } else if pressed {
            let hit = self.hit_actor(
                out.camera.eye.to_array(),
                self.player.look.direction().to_array(),
                SPECTATE_REACH,
            );
            self.life.spectate_target = hit.map(|h| h.id);
        } else if self.spectate_view().is_none() {
            self.life.spectate_target = None;
        }
        out.mining = MiningEvent::Idle;
        out.action = None;
        let update = self.stream_around(&out.camera);
        let events = self.dim.streamer.world_mut().drain_events();
        #[cfg(feature = "factory")]
        if let Some(models) = self.dim.simulation.remote_models() {
            let touched = models.on_remote_events(self.dim.streamer.world(), &events);
            self.dim.streamer.remesh(touched);
        }
        self.note_rigs(&events);
        self.feed.publish(events);
        let alpha = self
            .remote_life
            .as_mut()
            .map_or(1.0, |state| state.interpolate(dt));
        let camera = match &mut self.remote_life {
            Some(life) => life.slip.follow(out.camera, dt),
            None => out.camera,
        };
        let shown = FrameOutput {
            camera,
            meshes: update.meshes,
            removed: update.removed,
            target: None,
            mining: MiningEvent::Idle,
            holding: String::new(),
            drops: vec![],
            opened: None,
            opened_vault: None,
            notices: notes,
            chest: None,
            furnace: None,
            #[cfg(feature = "farm")]
            basket: None,
            #[cfg(feature = "factory")]
            sorter: None,
            #[cfg(feature = "factory")]
            cover: None,
            #[cfg(feature = "factory")]
            tank: None,
            #[cfg(feature = "factory")]
            label: None,
            vitals: self.vitals_view(),
            died: None,
            placed: None,
            space_mining: None,
            bench: false,
            enchant: None,
            environment: self.environment_view(),
            actors: self.actor_instances(alpha),
            fx_events: Vec::new(),
        };
        (shown, true)
    }

    /// 冒险模式客户端破坏预测门禁：无 `CanDestroy` 命中目标方块时提前拦截预测。
    pub(crate) fn adventure_allows_break(
        &self,
        pos: BlockPos,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(s) = survival.filter(|s| s.mode == Mode::Adventure) else {
            return true;
        };
        let Some(name) = self
            .block(pos)
            .and_then(|id| self.registry.def(id))
            .map(|d| d.name.as_str())
        else {
            return false;
        };
        s.inv
            .held()
            .is_some_and(|stack| s.items.can_destroy(stack, name))
    }

    /// 冒险模式客户端放置预测门禁：无 `CanPlaceOn` 命中被点击方块时提前拦截预测。
    pub(crate) fn adventure_allows_place(
        &self,
        target: Option<Hit>,
        hand: Hand,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(s) = survival.filter(|s| s.mode == Mode::Adventure) else {
            return true;
        };
        let Some(hit) = target else {
            return false;
        };
        let clicked = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let Some(name) = self
            .block(clicked)
            .and_then(|id| self.registry.def(id))
            .map(|d| d.name.as_str())
        else {
            return false;
        };
        let stack = match hand {
            Hand::Main => s.inv.held(),
            Hand::Off => s.inv.off_held(),
        };
        stack.is_some_and(|st| s.items.can_place_on(st, name))
    }
}

#[cfg(test)]
mod tests;
