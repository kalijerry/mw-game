//! 从 `fallback` 拆出：`play_at`、`current_device`、`is_silent` 等。

use super::*;

impl Backend for FallbackSpeaker {
    fn play(&mut self, play: &Play) {
        self.core.play_at(play, Instant::now());
    }

    fn take_notice(&mut self) -> Option<String> {
        FallbackSpeaker::take_notice(self)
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
        if let Some(stream) = self.core.inner.as_mut() {
            OutputStreamPort::start_music(stream, id, track, offset_ms, gain, pan, cutoff_hz);
        }
    }

    fn update_music(&mut self, gain: f32, pan: f32, cutoff_hz: Option<f32>) {
        if let Some(stream) = self.core.inner.as_mut() {
            OutputStreamPort::update_music(stream, gain, pan, cutoff_hz);
        }
    }

    fn stop_music(&mut self) {
        if let Some(stream) = self.core.inner.as_mut() {
            OutputStreamPort::stop_music(stream);
        }
    }
}

impl<O: OutputOpener> FallbackCore<O> {
    pub(crate) fn play_at(&mut self, play: &Play, now: Instant) {
        let stream_err = self
            .inner
            .as_ref()
            .and_then(OutputStreamPort::take_stream_error);
        if let Some(err) = stream_err {
            self.inner = None;
            self.backoff = RECONNECT_BASE_COOLDOWN;
            self.schedule_retry(now);
            self.notice = Some(format!("音频输出断开：{err}，已回退到无声模式"));
            return;
        }
        if let Some(stream) = self.inner.as_mut() {
            stream.play(play);
        }
    }

    pub(crate) fn current_device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    pub(crate) fn is_silent(&self) -> bool {
        self.inner.is_none()
    }

    pub(crate) fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }
}

impl FallbackSpeaker {
    /// 打开指定设备（`None` 为默认设备）；失败时不报错崩溃，自动进入无声模式并记录提示。
    pub fn open(device: Option<&str>, pack: Option<PathBuf>) -> Self {
        Self {
            core: FallbackCore::open(RodioOpener, device, pack, Instant::now()),
        }
    }

    /// 显式以无声模式创建，不探测系统声卡设备，也不会触发自动重连。
    pub fn silent(pack: Option<PathBuf>) -> Self {
        Self {
            core: FallbackCore::silent(RodioOpener, pack),
        }
    }

    /// 切换输出设备；失败时释放旧流、自动回退到无声模式并写入提示。
    pub fn switch_device(&mut self, device: Option<&str>) -> Result<(), String> {
        self.core.switch_device_at(device, Instant::now())
    }

    /// 立即按当前目标设备名尝试重新连接声卡。
    pub fn try_reconnect(&mut self) -> Result<(), String> {
        self.core.try_reconnect_at(Instant::now())
    }

    /// 断线后按冷却间隔限频尝试自动重连；未断线、显式静音或冷却未到时直接跳过。
    /// 返回本次是否实际发起了重连尝试。
    pub fn poll_reconnect(&mut self) -> bool {
        self.core.poll_reconnect_at(Instant::now())
    }

    /// 返回当前选中的输出设备名；`None` 表示默认设备。
    pub fn current_device(&self) -> Option<&str> {
        self.core.current_device()
    }

    /// 当前是否处于无声回退状态。
    pub fn is_silent(&self) -> bool {
        self.core.is_silent()
    }

    /// 取出一次性的状态提示消息（供宿主界面显示）。
    pub fn take_notice(&mut self) -> Option<String> {
        self.core.take_notice()
    }
}
