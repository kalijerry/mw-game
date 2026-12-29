//! 唱片机 3D 空间音乐播放调度：跟踪范围内最近正在播放的唱片机，实时更新距离衰减、
//! 左右声像与水下低通；玩家走进范围按游戏时间跳秒同步，离开范围或停播立刻停止。

use mw_audio::{Backend, Mixer};
use mw_play::JukeboxView;
use mw_world::BlockPos;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlayingKey {
    pos: BlockPos,
    track: u8,
    start_ms: u64,
}

/// 唱片机音频的跨帧状态。
#[derive(Default)]
pub struct JukeboxSound {
    current: Option<PlayingKey>,
}

impl JukeboxSound {
    /// 当前是否正在播放唱片机音乐。
    #[cfg(test)]
    pub fn active(&self) -> bool {
        self.current.is_some()
    }

    /// 推进一帧：选取最近且在可听半径内的播放中唱片机并同步后端音乐流。
    pub fn update(
        &mut self,
        eye: [f64; 3],
        now_ms: u64,
        mixer: &Mixer,
        backend: &mut dyn Backend,
        jukeboxes: &[JukeboxView],
    ) {
        let pick = jukeboxes
            .iter()
            .filter(|j| j.playing && (1..=15).contains(&j.track))
            .filter_map(|j| {
                let at = [
                    j.pos.x as f64 + 0.5,
                    j.pos.y as f64 + 0.5,
                    j.pos.z as f64 + 0.5,
                ];
                let d2 = (0..3).map(|k| (at[k] - eye[k]).powi(2)).sum::<f64>();
                let r = f64::from(j.radius.max(1));
                (d2 < r * r).then_some((d2, at, *j))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));

        let Some((_, at, view)) = pick else {
            if self.current.take().is_some() {
                backend.stop_music();
            }
            return;
        };
        let (gain, pan, cutoff_hz) = mixer.spatial_music(at, f32::from(view.radius.max(1)));
        let key = PlayingKey {
            pos: view.pos,
            track: view.track,
            start_ms: view.start_ms,
        };
        if self.current != Some(key) {
            let offset_ms = now_ms.saturating_sub(view.start_ms);
            let id = format!("base:jukebox.track_{}", view.track);
            backend.start_music(&id, view.track, offset_ms, gain, pan, cutoff_hz);
            self.current = Some(key);
        } else {
            backend.update_music(gain, pan, cutoff_hz);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::SoundTable;
    use mw_world::Coord;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Log {
        starts: Vec<(u8, u64)>,
        updates: Vec<(f32, f32)>,
        stops: usize,
    }
    struct Fake(Rc<RefCell<Log>>);
    impl Backend for Fake {
        fn play(&mut self, _: &mw_audio::Play) {}
        fn start_music(&mut self, _: &str, t: u8, off: u64, _: f32, _: f32, _: Option<f32>) {
            self.0.borrow_mut().starts.push((t, off));
        }
        fn update_music(&mut self, g: f32, p: f32, _: Option<f32>) {
            self.0.borrow_mut().updates.push((g, p));
        }
        fn stop_music(&mut self) {
            self.0.borrow_mut().stops += 1;
        }
    }

    #[test]
    fn enters_mid_track_pans_and_stops_out_of_range() {
        let log = Rc::new(RefCell::new(Log::default()));
        let mut backend = Fake(log.clone());
        let mut mixer = Mixer::new(SoundTable::default());
        mixer.set_listener(Some([0.0; 3]));
        mixer.set_right([1.0, 0.0]);
        let jb = JukeboxView {
            pos: BlockPos::new(10 as Coord, 0 as Coord, 0 as Coord),
            track: 7,
            next: 1,
            playing: true,
            start_ms: 1_000,
            radius: 48,
        };
        let mut sound = JukeboxSound::default();
        // 超出听距不播。
        sound.update([80.0, 0.0, 0.0], 5_000, &mixer, &mut backend, &[jb]);
        assert!(!sound.active());
        assert!(log.borrow().starts.is_empty());
        // 走进范围按游戏时间跳秒同步。
        sound.update([0.0, 0.0, 0.0], 5_000, &mixer, &mut backend, &[jb]);
        assert!(sound.active());
        assert_eq!(log.borrow().starts, vec![(7, 4_000)]);
        // 持续推进更新实时增益与声像。
        sound.update([2.0, 0.0, 0.0], 5_500, &mixer, &mut backend, &[jb]);
        assert_eq!(log.borrow().updates.len(), 1);
        assert!(log.borrow().updates[0].1 > 0.3);
        // 离开范围立刻停止。
        sound.update([90.0, 0.0, 0.0], 6_000, &mixer, &mut backend, &[jb]);
        assert!(!sound.active());
        assert_eq!(log.borrow().stops, 1);
    }
}
