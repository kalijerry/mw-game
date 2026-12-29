//! 可热回退的音频后端：设备打开失败、切换失败或运行中断线时自动降级到无声模式，
//! 支持按退避间隔限频自动重连，不会中断游戏主循环，并留下一次性提示供宿主界面展示。

use crate::Speaker;
use mw_audio::{Backend, Play};
use std::path::PathBuf;
use std::time::{Duration, Instant};
mod play_at;

/// 断线或打开失败后的首次自动重连冷却时间。
const RECONNECT_BASE_COOLDOWN: Duration = Duration::from_secs(2);
/// 自动重连退避上限，避免长期无声卡时频繁探测系统设备。
const RECONNECT_MAX_COOLDOWN: Duration = Duration::from_secs(30);

/// 单个可播放且可报告异步断线错误的输出流抽象（便于单元测试注入假后端）。
pub(crate) trait OutputStreamPort {
    fn play(&mut self, play: &Play);
    fn take_stream_error(&self) -> Option<String>;
    fn start_music(
        &mut self,
        _id: &str,
        _track: u8,
        _offset_ms: u64,
        _gain: f32,
        _pan: f32,
        _cutoff_hz: Option<f32>,
    ) {
    }
    fn update_music(&mut self, _gain: f32, _pan: f32, _cutoff_hz: Option<f32>) {}
    fn stop_music(&mut self) {}
}

/// 输出流打开器抽象（便于单元测试模拟断开、重试失败与恢复）。
pub(crate) trait OutputOpener {
    type Stream: OutputStreamPort;
    fn open(&mut self, device: Option<&str>, pack: Option<PathBuf>)
        -> Result<Self::Stream, String>;
}

impl OutputStreamPort for Speaker {
    fn play(&mut self, play: &Play) {
        <Speaker as Backend>::play(self, play);
    }

    fn take_stream_error(&self) -> Option<String> {
        Speaker::take_stream_error(self)
    }

    fn start_music(
        &mut self,
        id: &str,
        track: u8,
        offset_ms: u64,
        gain: f32,
        pan: f32,
        cutoff_hz: Option<f32>,
    ) {
        <Speaker as Backend>::start_music(self, id, track, offset_ms, gain, pan, cutoff_hz);
    }

    fn update_music(&mut self, gain: f32, pan: f32, cutoff_hz: Option<f32>) {
        <Speaker as Backend>::update_music(self, gain, pan, cutoff_hz);
    }

    fn stop_music(&mut self) {
        <Speaker as Backend>::stop_music(self);
    }
}

struct RodioOpener;

impl OutputOpener for RodioOpener {
    type Stream = Speaker;

    fn open(
        &mut self,
        device: Option<&str>,
        pack: Option<PathBuf>,
    ) -> Result<Self::Stream, String> {
        Speaker::open_named(device, pack)
    }
}

/// 泛化的热回退状态机，持有退避计时与一次性提示。
pub(crate) struct FallbackCore<O: OutputOpener> {
    opener: O,
    inner: Option<O::Stream>,
    pack: Option<PathBuf>,
    device: Option<String>,
    notice: Option<String>,
    auto_reconnect: bool,
    next_reconnect: Option<Instant>,
    backoff: Duration,
}

impl<O: OutputOpener> FallbackCore<O> {
    pub(crate) fn open(
        mut opener: O,
        device: Option<&str>,
        pack: Option<PathBuf>,
        now: Instant,
    ) -> Self {
        let target = device.map(str::to_owned);
        match opener.open(device, pack.clone()) {
            Ok(stream) => Self {
                opener,
                inner: Some(stream),
                pack,
                device: target,
                notice: None,
                auto_reconnect: true,
                next_reconnect: None,
                backoff: RECONNECT_BASE_COOLDOWN,
            },
            Err(err) => {
                let mut core = Self {
                    opener,
                    inner: None,
                    pack,
                    device: target,
                    notice: Some(format!("{err}，已回退到无声模式")),
                    auto_reconnect: true,
                    next_reconnect: None,
                    backoff: RECONNECT_BASE_COOLDOWN,
                };
                core.schedule_retry(now);
                core
            }
        }
    }

    pub(crate) fn silent(opener: O, pack: Option<PathBuf>) -> Self {
        Self {
            opener,
            inner: None,
            pack,
            device: None,
            notice: None,
            auto_reconnect: false,
            next_reconnect: None,
            backoff: RECONNECT_BASE_COOLDOWN,
        }
    }

    fn schedule_retry(&mut self, now: Instant) {
        self.next_reconnect = Some(now + self.backoff);
        self.backoff = self.backoff.saturating_mul(2).min(RECONNECT_MAX_COOLDOWN);
    }

    fn clear_retry(&mut self) {
        self.next_reconnect = None;
        self.backoff = RECONNECT_BASE_COOLDOWN;
    }

    fn recovered_notice(device: Option<&str>) -> String {
        match device {
            Some(name) => format!("音频输出已恢复：{name}"),
            None => "音频输出已恢复默认设备".to_string(),
        }
    }

    pub(crate) fn switch_device_at(
        &mut self,
        device: Option<&str>,
        now: Instant,
    ) -> Result<(), String> {
        self.auto_reconnect = true;
        self.device = device.map(str::to_owned);
        self.backoff = RECONNECT_BASE_COOLDOWN;
        match self.opener.open(device, self.pack.clone()) {
            Ok(stream) => {
                self.inner = Some(stream);
                self.clear_retry();
                self.notice = Some(match device {
                    Some(name) => format!("已切换输出设备：{name}"),
                    None => "已切换为默认输出设备".to_string(),
                });
                Ok(())
            }
            Err(err) => {
                self.inner = None;
                self.schedule_retry(now);
                self.notice = Some(format!("切换输出设备失败：{err}，已回退到无声模式"));
                Err(err)
            }
        }
    }

    pub(crate) fn try_reconnect_at(&mut self, now: Instant) -> Result<(), String> {
        self.auto_reconnect = true;
        let target = self.device.clone();
        match self.opener.open(target.as_deref(), self.pack.clone()) {
            Ok(stream) => {
                self.inner = Some(stream);
                self.clear_retry();
                self.notice = Some(Self::recovered_notice(target.as_deref()));
                Ok(())
            }
            Err(err) => {
                self.inner = None;
                self.schedule_retry(now);
                self.notice = Some(format!("音频重连失败：{err}，已回退到无声模式"));
                Err(err)
            }
        }
    }

    /// 按冷却与退避限制尝试自动重连；返回本次是否发起了重连尝试。
    /// 后台自动重连失败时不覆盖提示，避免反复弹出错误通知。
    pub(crate) fn poll_reconnect_at(&mut self, now: Instant) -> bool {
        if !self.auto_reconnect || self.inner.is_some() {
            return false;
        }
        if self.next_reconnect.is_some_and(|at| now < at) {
            return false;
        }
        let target = self.device.clone();
        match self.opener.open(target.as_deref(), self.pack.clone()) {
            Ok(stream) => {
                self.inner = Some(stream);
                self.clear_retry();
                self.notice = Some(Self::recovered_notice(target.as_deref()));
            }
            Err(_) => {
                self.schedule_retry(now);
            }
        }
        true
    }
}

/// 带设备切换、限频自动重连与无声热回退的音频后端。
pub struct FallbackSpeaker {
    core: FallbackCore<RodioOpener>,
}

#[cfg(test)]
mod tests;
