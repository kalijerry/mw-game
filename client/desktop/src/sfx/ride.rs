//! 乘坐的声音：船划水，矿车滚轨（越快调子越高），坐骑蹄声；撞停时一声闷响。

use mw_audio::{Cue, Sound, Surface};
use mw_play::Ride;

/// 船走多远划一下水、坐骑走多远落一次蹄（格）。
const STROKE: f32 = 1.6;
const HOOF: f32 = 1.2;
/// 矿车滚动声的片段长与重叠（秒），与默认包一致。
const PIECE: f32 = 1.0;
const OVERLAP: f32 = 0.25;
/// 速度从高于 `FAST` 一下掉到低于 `STOPPED`（格每秒）算撞上了。
const FAST: f32 = 4.0;
const STOPPED: f32 = 0.5;

#[derive(Default)]
pub struct RideSound {
    travelled: f32,
    wait: f32,
    speed: f32,
}

impl RideSound {
    /// `moved` 是这一帧走过的水平格数。
    pub fn update(
        &mut self,
        dt: f32,
        moved: f32,
        ride: Ride,
        ground: Surface,
        at: [f32; 3],
    ) -> Vec<Cue> {
        let mut cues = Vec::new();
        let speed = if dt > 0.0 { moved / dt } else { 0.0 };
        if self.speed > FAST && speed < STOPPED {
            cues.push(Cue::new(Sound::Land).volume(0.8).at(at));
        }
        self.speed = speed;
        self.travelled += moved;
        self.wait -= dt;
        match ride {
            Ride::Boat if self.travelled >= STROKE => {
                self.travelled = 0.0;
                cues.push(Cue::new(Sound::Splash).volume(0.3).pitch(1.2).at(at));
            }
            Ride::Mount if self.travelled >= HOOF => {
                self.travelled = 0.0;
                cues.push(Cue::new(Sound::Step(ground)).volume(0.9).pitch(0.75).at(at));
            }
            Ride::Cart if self.wait <= 0.0 && speed > STOPPED => {
                let pitch = (0.8 + speed / 16.0).min(1.4);
                self.wait = (PIECE - OVERLAP) / pitch;
                let loud = (0.4 + speed / 12.0).min(1.0);
                cues.push(Cue::new(Sound::Cart).volume(loud).pitch(pitch).at(at));
            }
            _ => {}
        }
        cues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ride: Ride, speed: f32, frames: u32) -> Vec<Cue> {
        let mut r = RideSound::default();
        (0..frames)
            .flat_map(|_| r.update(0.05, speed * 0.05, ride, Surface::Grass, [0.0; 3]))
            .collect()
    }

    #[test]
    fn a_faster_cart_rolls_higher_and_louder() {
        let (slow, fast) = (run(Ride::Cart, 2.0, 40), run(Ride::Cart, 8.0, 40));
        assert!(fast[0].pitch > slow[0].pitch && fast[0].volume > slow[0].volume);
        assert!(run(Ride::Cart, 0.0, 40).is_empty(), "停着不响");
    }

    #[test]
    fn boats_splash_mounts_clop_and_a_sudden_stop_thuds() {
        assert!(run(Ride::Boat, 4.0, 40)
            .iter()
            .all(|c| c.sound == Sound::Splash));
        assert!(!run(Ride::Mount, 4.0, 40).is_empty());
        let mut r = RideSound::default();
        r.update(0.05, 0.4, Ride::Cart, Surface::Metal, [0.0; 3]);
        let cues = r.update(0.05, 0.0, Ride::Cart, Surface::Metal, [0.0; 3]);
        assert!(cues.iter().any(|c| c.sound == Sound::Land));
    }
}
