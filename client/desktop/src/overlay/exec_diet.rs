//! `/diet`：查看当前饮食状态（饱食、饱和、营养与多样性）。

use super::Overlay;
use mw_play::VoxelGame;
use mw_ui::i18n::tr_args;

impl Overlay {
    pub(super) fn diet_command(&mut self, game: &mut VoxelGame) {
        let h = game.hunger_view();
        let n = game.nutrition();
        let sat = format!("{:.1}", h.saturation as f32 / 1000.0);
        self.say_ok(tr_args(
            "desk.exec.diet_status",
            &[
                ("bar", &h.bar.to_string()),
                ("max", &h.max.to_string()),
                ("sat", &sat),
                ("g", &n.nutrients[0].to_string()),
                ("p", &n.nutrients[1].to_string()),
                ("m", &n.nutrients[2].to_string()),
                ("d", &n.nutrients[3].to_string()),
                ("variety", &n.variety.to_string()),
            ],
        ));
        let b = n.buffs;
        self.say_ok(tr_args(
            "desk.exec.diet_buffs",
            &[
                ("move", &b.move_speed.to_string()),
                ("regen", &b.regen.to_string()),
                ("melee", &b.melee.to_string()),
                ("fall", &b.fall_damage.to_string()),
                ("mine", &b.mine.to_string()),
            ],
        ));
    }
}
