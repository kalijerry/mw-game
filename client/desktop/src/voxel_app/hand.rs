//! 每帧把玩家手上的情况交给第一人称的手。

use super::Play;
use crate::hand::View;
use glam::Vec3;
use mw_player::{FrameInput, ViewMode};
use mw_scene::voxel::held::Input;

impl Play {
    pub(super) fn update_hand(
        &mut self,
        out: &mw_play::FrameOutput,
        input: &FrameInput,
        (at, forward, up): (glam::DVec3, Vec3, Vec3),
        dt: f32,
    ) {
        let ui = &self.vui.ui;
        let (held, open) = (ui.player().held(), ui.open());
        let off = ui.player().off_held();
        let player = self.game.player();
        let velocity = player.body.vel;
        let walking = if player.body.on_ground {
            velocity.x.hypot(velocity.z)
        } else {
            0.
        };
        let aimed = out.target.is_some() && held.is_some();
        let used = out.placed.is_some() || (input.use_pressed && aimed && !open);
        // 放置也挥一下，别人看得见。
        if (input.attack_held && !open) || used {
            self.peers.swing();
        }
        let motion = Input {
            key: 0,
            attack: input.attack_held && !open,
            used,
            eating: self.game.hunger_view().eating > 0.,
            walking,
            draw: self.game.bow_draw(),
            look: [player.look.yaw, player.look.pitch],
            dt,
        };
        let shown = self.overlay.shown
            && self.overlay.view == ViewMode::First
            && !self.command.active()
            && !out.vitals.dead
            && ui.mode() != crate::survival::Mode::Spectator;
        let view = View {
            outfit: self.moving.hand_outfit(&self.game),
            held,
            off,
            items: ui.items(),
            eye: at,
            forward,
            up,
            aim: if out.vitals.dead {
                None
            } else if self.shows_self() {
                let way = self
                    .game
                    .space_view()
                    .map_or_else(|| player.look.direction(), |(way, _)| way);
                Some((out.camera.eye, way))
            } else {
                Some((at, forward))
            },
            shown,
            input: motion,
        };
        self.gpu.update_hand(&mut self.hand, &self.game, view);
    }
}
