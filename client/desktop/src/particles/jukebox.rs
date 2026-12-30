//! 正在播放的唱片机按固定间隔冒音符粒子。

use super::ParticleHost;
use mw_play::VoxelGame;
use mw_scene::voxel::particles::music_note;

/// 两次冒音符之间的秒数。
const NOTE_EVERY: f32 = 0.65;
/// 只给眼睛周围这么远内的唱片机冒音符。
const NOTE_RANGE: f64 = 32.0;

impl ParticleHost {
    pub(super) fn step_jukebox_notes(&mut self, game: &VoxelGame, dt: f32) {
        self.note_timer = (self.note_timer - dt).max(0.0);
        if self.note_timer > 0.0 {
            return;
        }
        let jukeboxes = game.active_jukeboxes();
        if !jukeboxes.iter().any(|j| j.playing) {
            return;
        }
        self.note_timer = NOTE_EVERY;
        let eye = game.player().body.pos;
        for jb in jukeboxes.into_iter().filter(|j| j.playing) {
            let at = [
                jb.pos.x as f64 + 0.5,
                jb.pos.y as f64 + 1.15,
                jb.pos.z as f64 + 0.5,
            ];
            let d2 = (at[0] - eye.x).powi(2) + (at[1] - eye.y).powi(2) + (at[2] - eye.z).powi(2);
            if d2 <= NOTE_RANGE * NOTE_RANGE {
                let phase = self.note_phase.wrapping_add(jb.track);
                self.sys.emit(&music_note(at, phase));
            }
        }
        self.note_phase = self.note_phase.wrapping_add(1);
    }
}
