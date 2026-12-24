//! `sfx::tap` 单元测试：验证环形缓冲淘汰与直通包装透明性。

use super::*;
use mw_audio::{Sound, Space};
use mw_playtest::AudioDistanceBand;

#[derive(Default)]
struct Count(usize);
impl Backend for Count {
    fn play(&mut self, _: &Play) {
        self.0 += 1;
    }
}

#[test]
fn ring_buffer_evicts_oldest_and_passthrough_is_transparent() {
    let mut raw = TapBackend::passthrough(Count::default());
    let p = Play {
        sound: Some(Sound::Bell),
        id: "base:bell".into(),
        key: "bell".into(),
        channel: Channel::Blocks,
        file: Some("bell.wav".into()),
        at: Some([10.0, 20.0, 30.0]),
        volume: 0.5,
        pitch: 1.0,
        space: Space {
            positioned: true,
            dir: [-1.0, 0.0, 0.0],
            distance: 5.0,
            ..Space::default()
        },
    };
    raw.play(&p);
    assert_eq!(raw.inner.0, 1);

    let tap = TapHandle::new(2);
    let mut wrapped = TapBackend::new(Count::default(), tap.clone());
    wrapped.play(&p);
    wrapped.play(&p);
    wrapped.play(&p);
    assert_eq!(wrapped.inner.0, 3);
    let (next, cues) = tap.cues_since(0, 10);
    assert_eq!(next, 3);
    assert_eq!(cues.len(), 2);
    assert_eq!(cues[0].seq, 1);
    assert!((cues[0].azimuth_deg + 90.0).abs() < 1e-3);
    assert_eq!(cues[0].distance_band, AudioDistanceBand::Near);
}
