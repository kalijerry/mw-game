//! 机器干活的声音：附近在干活的机器按动静分类，每类跟着最近的那台一段接一段地响，停工就没了。

use mw_audio::synth::MACHINE_STEP_S;
use mw_audio::{attenuation, Cue, MachineNoise, Sound};
use mw_scene::voxel::rig::Voice;

/// 听得见的最远距离（格）。
pub const RADIUS: f32 = 20.0;
/// 附近没有机器在干活时隔多久再找一次（秒）。
const POLL_S: f32 = 0.25;
/// 贴着机器时的音量。
const LOUD: f32 = 0.5;

fn noise(voice: Voice) -> MachineNoise {
    match voice {
        Voice::Press => MachineNoise::Press,
        Voice::Turn => MachineNoise::Turn,
        Voice::Shake => MachineNoise::Shake,
        Voice::Hum => MachineNoise::Hum,
    }
}

/// 机器声音的跨帧状态。
#[derive(Default)]
pub struct MachineSounds {
    wait: f32,
    active: bool,
}

impl MachineSounds {
    /// 最近一次探测有没有听得见的机器。
    pub fn active(&self) -> bool {
        self.active
    }

    /// 推进一帧。到点才调用 `working` 问附近哪几类机器在干活、各自最近那台在哪。
    pub fn update(
        &mut self,
        dt: f32,
        listener: [f64; 3],
        working: impl FnOnce() -> Vec<(Voice, [f64; 3])>,
    ) -> Vec<Cue> {
        self.wait -= dt;
        if self.wait > 0.0 {
            return Vec::new();
        }
        let cues: Vec<Cue> = working()
            .into_iter()
            .filter_map(|(voice, at)| {
                let near = attenuation(Some(at), Some(listener), Some(RADIUS));
                let volume = near * near * LOUD;
                let cue = Cue::new(Sound::Machine(noise(voice)));
                (volume > 0.0).then(|| cue.at(at).volume(volume))
            })
            .collect();
        // 接着响时欠下的一点时间记着，免得越接越晚；刚开始响时从现在算。
        let late = if self.active { self.wait } else { 0.0 };
        self.active = !cues.is_empty();
        self.wait = if self.active {
            (late + MACHINE_STEP_S).max(0.0)
        } else {
            POLL_S
        };
        cues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAR: [f64; 3] = [0.0; 3];

    #[test]
    fn each_kind_follows_on_each_second_and_stops_with_the_machines() {
        let mut sound = MachineSounds::default();
        let both = || {
            vec![
                (Voice::Press, [2.0, 0.0, 0.0]),
                (Voice::Turn, [8.0, 0.0, 0.0]),
            ]
        };
        // 0.1 秒一帧走 3 秒：第 0、1、2 秒各接一段，一次两类。
        let heard: Vec<Cue> = (0..29).flat_map(|_| sound.update(0.1, EAR, both)).collect();
        assert_eq!(heard.len(), 6);
        assert!(heard[0].volume > heard[1].volume, "远的轻");
        assert!(sound.active());
        assert!((0..30).all(|_| sound.update(0.1, EAR, Vec::new).is_empty()));
        assert!(!sound.active());
    }
}
