//! 从 `walk` 拆出：`walk`、`space_view`、`space_camera`。

use super::*;

impl VoxelGame {
    /// 玩家走一帧。没有附着空间时就是在主世界走。
    ///
    /// 在空间里时，那里的挖放当场做完；返回的准星和动作都清空，后面的步骤不会拿格子坐标去改主世界。
    pub(crate) fn walk(
        &mut self,
        input: &FrameInput,
        dt: f32,
        now_ms: u64,
        held: (Option<BlockId>, Hand),
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> FrameOutput {
        self.dim.spaces.now_ms = now_ms;
        self.dim.spaces.target = None;
        self.dim.spaces.block_cue = None;
        self.dim.spaces.flying = self.player.body.flying;
        #[cfg(feature = "factory")]
        self.turn_rotors(now_ms);
        if self.dim.spaces.quiet() {
            self.dim.spaces.view = None;
            self.forget_stance();
            let world = WorldView::new(self.dim.streamer.world(), &*self.registry)
                .with_physics(&self.physics);
            let mut out = self.player.update(&world, input, dt);
            if self.clamp_player_horizontal(now_ms, notices) {
                out.camera = self.player.camera();
            }
            return out;
        }
        self.lean_view(dt);
        let free_to_walk =
            !self.player.body.flying && self.riding().is_none() && self.driving().is_none();
        let world =
            WorldView::new(self.dim.streamer.world(), &*self.registry).with_physics(&self.physics);
        let host = &mut self.dim.spaces;
        host.restore(&mut self.player);
        let current = host.rider.current();
        let (step_kind, mut out) = {
            let nearby = host.nearby(now_ms);
            let here = nearby.iter().find(|n| Some(n.key) == current);
            let kind = here.and_then(|n| match n.placed.grid {
                Grid::Ring(_) if free_to_walk => Some((n.key, true)),
                Grid::Straight
                    if free_to_walk
                        && host
                            .yard
                            .as_ref()
                            .is_some_and(|y| y.cabin_sample(n.key).is_some()) =>
                {
                    Some((n.key, false))
                }
                _ => None,
            });
            match (here, kind) {
                (Some(n), Some(_)) => {
                    let (saved_body, saved_prev) =
                        (self.player.body.clone(), self.player.previous());
                    let no_move = FrameInput {
                        movement: MoveInput {
                            sneak: input.movement.sneak,
                            // 双击跳跃起飞在这里认；起跳本身归下面的附着步。
                            jump: input.movement.jump,
                            ..MoveInput::default()
                        },
                        ..*input
                    };
                    let mut out = self.player.update(&n.view(&*self.registry), &no_move, dt);
                    out.report.jumped = false;
                    let look = self.player.look;
                    let took_off = self.player.body.flying;
                    self.player.body = saved_body;
                    if took_off {
                        self.player.body.flying = true;
                        self.player.body.on_ground = false;
                        self.player.body.contact = None;
                        self.player.body.vel.y = 0.0;
                    }
                    self.player.carry(Carried {
                        pos: self.player.body.pos,
                        previous: saved_prev,
                        vel: self.player.body.vel,
                        look,
                    });
                    (kind.filter(|_| !took_off), out)
                }
                (Some(n), None) => (
                    None,
                    self.player.update(&n.view(&*self.registry), input, dt),
                ),
                (None, _) => (None, self.player.update(&world, input, dt)),
            }
        };
        if let Some((key, is_ring)) = step_kind {
            self.dim.spaces.step_attached_physics(
                &mut self.player,
                &self.registry,
                &input.movement,
                (key, is_ring, now_ms, dt),
                FORGE_MAG_BOOTS,
            );
            out.camera = self.player.camera();
        }
        // 坐着时跟着座位，不换空间。
        if self.riding().is_none() && self.driving().is_none() {
            // 双击跳跃在本帧才生效，选空间前同步，避免沿用起飞前的环面接触。
            self.dim.spaces.flying = self.player.body.flying;
            let mut rider = std::mem::take(&mut self.dim.spaces.rider);
            let nearby = self.dim.spaces.nearby(now_ms);
            rider.update(
                &mut self.player,
                &nearby,
                &Loaded(world),
                &*self.registry,
                dt,
            );
            self.dim.spaces.rider = rider;
        }
        let seen = out.target;
        if let Some(key) = current {
            self.dim.spaces.note_aim(key, &out);
            if let Some(UseAction::Use(c)) = out.action {
                self.open_aboard(key, BlockPos::new(c.x, c.y, c.z));
            }
            if self.remote_life.is_none() {
                let own = survival.as_deref_mut();
                self.edit_space(key, &out, held, own, notices);
            } else {
                let tool = crate::spaces::fleet::online_edit::holds_plate_tool(survival.as_deref());
                self.edit_deck(key, &out, input, held, tool, notices);
            }
            (out.target, out.action, out.mining) = (None, None, MiningEvent::Idle);
        }
        let (eye, turn) = self.dim.spaces.rider.camera(&self.player);
        self.dim.spaces.view = Some((eye, turn));
        self.note_stance(dt);
        if self.work_outside((input, dt), seen, held, survival, notices) {
            super::super::fleet::hide(&mut out);
        }
        if self.dim.spaces.rider.current().is_some() {
            self.dim.spaces.stow(&mut self.player);
            out.camera = self.player.camera();
            out.camera.eye = eye.into();
            (out.camera.yaw, out.camera.pitch) = (self.player.look.yaw, self.player.look.pitch);
        } else if self.clamp_player_horizontal(now_ms, notices) || current.is_some() {
            out.camera = self.player.camera();
        }
        out
    }

    /// 画面的前方和上方，主世界方向。没有附着空间时为 `None`。
    pub fn space_view(&self) -> Option<(Vec3, Vec3)> {
        let (_, turn) = self.dim.spaces.view?;
        let way = |d| Vec3::from(turn.apply(d).map(|v| v as f32));
        Some(self.tilted((way([0.0, 0.0, -1.0]), way([0.0, 1.0, 0.0]))))
    }

    /// 镜头在主世界里的位置和完整转动，含歪斜。没有附着空间时为 `None`，用普通镜头即可。
    ///
    /// 离开空间后还会歪一小会儿再扶正，所以在主世界里也要用它。
    pub fn space_camera(&self) -> Option<([f64; 3], mw_motion::Quat)> {
        self.dim.spaces.view
    }
}
