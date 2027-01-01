//! 便携摄像机。过滤显示空间的场景颜色，手持物与界面仍在滤镜之后绘制。
mod signal;

use crate::Renderer;
use signal::Signal;
use wgpu::*;

pub(crate) const SOURCE: &str = include_str!("tape.wgsl");

/// 各强度为 0 到 100。色度模式 0 保留原色，1 用 4:1:1，2 用 4:2:0。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TapeSettings {
    pub gain: u8,
    pub smear: u8,
    pub shot: u8,
    pub dark: u8,
    pub blotches: u8,
    pub columns: u8,
    pub defects: u8,
    pub chroma: u8,
    pub bleed: u8,
    pub blocks: u8,
    pub ringing: u8,
    pub dropout: u8,
    pub interlace: u8,
    pub hz50: bool,
}

impl TapeSettings {
    fn sensor_noise(self) -> bool {
        self.shot | self.dark | self.blotches | self.columns | self.defects != 0
    }

    fn temporal(self) -> bool {
        self.dropout | self.interlace != 0
    }

    fn active(self) -> bool {
        self.temporal()
            || self.sensor_noise()
            || self.gain | self.smear | self.chroma | self.bleed | self.blocks | self.ringing != 0
    }
}

#[derive(Default)]
pub(crate) struct Tape {
    settings: TapeSettings,
    pass: Option<Box<Signal>>,
    failed: bool,
    clock: Clock,
}

impl Renderer {
    /// 摄像机独立于光学镜头与画质。关闭时立即释放中间图和历史。
    pub fn set_tape(&mut self, settings: TapeSettings) {
        let tape = &mut self.lens.tape;
        if tape.settings == settings {
            return;
        }
        if !settings.active() {
            *tape = Tape::default();
            return;
        }
        tape.settings = settings;
        tape.restart();
        tape.failed = false;
    }
}

impl Tape {
    pub(crate) fn restart(&mut self) {
        self.clock = Clock::default();
    }

    pub(crate) fn replaces_grain(&self) -> bool {
        self.pass.is_some() && self.settings.sensor_noise()
    }

    pub(crate) fn input(&mut self, device: &Device, target: &TextureView) -> Option<TextureView> {
        if !self.settings.active() || self.failed {
            return None;
        }
        let t = target.texture();
        let size = [t.width(), t.height()];
        let format = t.format();
        let history = self.settings.temporal();
        let smear = self.settings.smear > 0;
        if !self
            .pass
            .as_ref()
            .is_some_and(|p| p.fits(size, format, history, smear))
        {
            self.restart();
            self.pass = match crate::guarded(device, || {
                Box::new(Signal::new(
                    device,
                    size,
                    format,
                    history,
                    smear,
                    self.pass.as_deref(),
                ))
            }) {
                Ok(p) => Some(p),
                Err(e) => {
                    self.failed = true;
                    eprintln!("摄像机效果不可用，保留原画面：{e}");
                    None
                }
            };
        }
        self.pass.as_ref().map(|pass| pass.input().clone())
    }

    pub(crate) fn compose(
        &mut self,
        q: &Queue,
        encoder: &mut CommandEncoder,
        out: &TextureView,
        ms: f32,
    ) {
        if let Some(pass) = &mut self.pass {
            let state = self.clock.advance(self.settings, ms);
            pass.draw(q, encoder, out, self.settings, state);
        }
    }
}

// 场序由显示时间驱动。连续调参、暂停很久或切换世界时，首帧只用当前图。
#[derive(Default)]
struct Clock {
    phase: f32,
    tick: u32,
    valid: bool,
    skipped: bool,
}

impl Clock {
    fn advance(&mut self, settings: TapeSettings, ms: f32) -> [f32; 3] {
        let hz = if settings.hz50 { 50. } else { 60. };
        let history = self.valid && (0.0..250.0).contains(&ms);
        self.valid = true;
        self.phase += ms.clamp(0., 250.) * hz * 0.001;
        let step = self.phase.floor() as u32;
        self.phase -= step as f32;
        self.tick = self.tick.wrapping_add(step);
        // 每个场只抽签一次。强度最高时平均每秒回看约两帧，不连续丢失大段运动。
        let hash = self
            .tick
            .wrapping_mul(0x9e3779b9)
            .rotate_right(13)
            .wrapping_mul(0x85ebca6b);
        let skip = history
            && !self.skipped
            && step > 0
            && hash >> 16 < u32::from(settings.dropout.min(100)) * 22;
        self.skipped = skip;
        [
            (self.tick & 65535) as f32,
            u8::from(history) as f32,
            u8::from(skip) as f32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_rate_uses_elapsed_time_and_never_replays_twice_in_a_row() {
        for (hz50, expected) in [(false, 60), (true, 50)] {
            let s = TapeSettings {
                dropout: 100,
                hz50,
                ..Default::default()
            };
            let mut clock = Clock::default();
            let mut skipped = 0;
            for _ in 0..500 {
                let previous = clock.skipped;
                clock.advance(s, 20.);
                if clock.skipped {
                    assert!(!previous);
                    skipped += 1;
                }
            }
            assert!(skipped > 0);
            assert_eq!(clock.tick, expected * 10);
            assert_eq!(clock.advance(s, 300.)[1..], [0., 0.]);
        }
    }

    #[test]
    fn cadence_alone_does_not_allocate_a_pass() {
        let mut s = TapeSettings {
            hz50: true,
            ..Default::default()
        };
        assert!(!s.active());
        s.columns = 1;
        assert!(s.active() && s.sensor_noise() && !s.temporal());
        s.columns = 0;
        s.interlace = 1;
        assert!(s.active() && !s.sensor_noise() && s.temporal());
    }
}
