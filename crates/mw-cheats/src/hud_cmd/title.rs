//! 标题、副标题与动作栏（`/title`）按游戏刻推进的时间状态。

/// 动作栏默认持续刻数（20 刻/秒下约 3 秒）。
pub const DEFAULT_ACTIONBAR_TICKS: u64 = 60;

/// 标题淡入、停留、淡出时长（单位：游戏刻）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleTimes {
    /// 淡入刻数。
    pub fade_in_ticks: u64,
    /// 停留刻数。
    pub stay_ticks: u64,
    /// 淡出刻数。
    pub fade_out_ticks: u64,
}

impl Default for TitleTimes {
    fn default() -> Self {
        Self {
            fade_in_ticks: 10,
            stay_ticks: 70,
            fade_out_ticks: 20,
        }
    }
}

impl TitleTimes {
    /// 总持续刻数（饱和加法防溢出）。
    #[must_use]
    pub const fn total_ticks(self) -> u64 {
        self.fade_in_ticks
            .saturating_add(self.stay_ticks)
            .saturating_add(self.fade_out_ticks)
    }
}

/// 标题当前动画阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitlePhase {
    /// 隐藏或已结束。
    Hidden,
    /// 淡入阶段。
    FadeIn,
    /// 停留阶段。
    Stay,
    /// 淡出阶段。
    FadeOut,
}

/// 按游戏刻推进的标题、副标题与动作栏状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TitleState {
    times: TitleTimes,
    title: Option<String>,
    subtitle: Option<String>,
    actionbar: Option<String>,
    elapsed_ticks: u64,
    actionbar_remaining_ticks: u64,
}

impl TitleState {
    /// 创建默认隐藏状态。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置淡入/停留/淡出刻数。
    pub fn set_times(&mut self, times: TitleTimes) {
        self.times = times;
    }

    /// 当前时间配置。
    #[must_use]
    pub const fn times(&self) -> TitleTimes {
        self.times
    }

    /// 展示主标题并从第 0 刻重新计时。
    pub fn show_title(&mut self, text: &str) {
        if self.times.total_ticks() == 0 {
            self.title = None;
            self.subtitle = None;
            self.elapsed_ticks = 0;
            return;
        }
        self.title = Some(text.to_owned());
        self.elapsed_ticks = 0;
    }

    /// 设置副标题文本。
    pub fn set_subtitle(&mut self, text: &str) {
        self.subtitle = Some(text.to_owned());
    }

    /// 展示动作栏文本；`duration_ticks == 0` 时立即清空。
    pub fn show_actionbar(&mut self, text: &str, duration_ticks: u64) {
        if duration_ticks == 0 {
            self.actionbar = None;
            self.actionbar_remaining_ticks = 0;
            return;
        }
        self.actionbar = Some(text.to_owned());
        self.actionbar_remaining_ticks = duration_ticks;
    }

    /// 清空全部显示文本与计时，保留 `times` 配置。
    pub fn clear(&mut self) {
        self.title = None;
        self.subtitle = None;
        self.actionbar = None;
        self.elapsed_ticks = 0;
        self.actionbar_remaining_ticks = 0;
    }

    /// 清空全部显示文本并恢复默认 `times`。
    pub fn reset(&mut self) {
        self.clear();
        self.times = TitleTimes::default();
    }

    /// 按指定游戏刻数确定性推进状态。
    pub fn tick(&mut self, ticks: u64) {
        if self.title.is_some() {
            self.elapsed_ticks = self.elapsed_ticks.saturating_add(ticks);
            if self.elapsed_ticks >= self.times.total_ticks() {
                self.title = None;
                self.subtitle = None;
                self.elapsed_ticks = 0;
            }
        }
        if self.actionbar.is_some() {
            self.actionbar_remaining_ticks = self.actionbar_remaining_ticks.saturating_sub(ticks);
            if self.actionbar_remaining_ticks == 0 {
                self.actionbar = None;
            }
        }
    }

    /// 当前主标题阶段。
    #[must_use]
    pub fn phase(&self) -> TitlePhase {
        if self.title.is_none() {
            return TitlePhase::Hidden;
        }
        let fade_in_end = self.times.fade_in_ticks;
        let stay_end = fade_in_end.saturating_add(self.times.stay_ticks);
        if self.elapsed_ticks < fade_in_end {
            TitlePhase::FadeIn
        } else if self.elapsed_ticks < stay_end {
            TitlePhase::Stay
        } else if self.elapsed_ticks < self.times.total_ticks() {
            TitlePhase::FadeOut
        } else {
            TitlePhase::Hidden
        }
    }

    /// 当前主/副标题不透明度（`0.0..=1.0`）。
    #[must_use]
    pub fn opacity(&self) -> f32 {
        match self.phase() {
            TitlePhase::Hidden => 0.0,
            TitlePhase::FadeIn => {
                (self.elapsed_ticks as f32 / self.times.fade_in_ticks as f32).clamp(0.0, 1.0)
            }
            TitlePhase::Stay => 1.0,
            TitlePhase::FadeOut => {
                let stay_end = self
                    .times
                    .fade_in_ticks
                    .saturating_add(self.times.stay_ticks);
                let out_elapsed = self.elapsed_ticks.saturating_sub(stay_end);
                (1.0 - out_elapsed as f32 / self.times.fade_out_ticks as f32).clamp(0.0, 1.0)
            }
        }
    }

    /// 当前主标题文本。
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// 当前副标题文本。
    #[must_use]
    pub fn subtitle(&self) -> Option<&str> {
        self.subtitle.as_deref()
    }

    /// 当前动作栏文本。
    #[must_use]
    pub fn actionbar(&self) -> Option<&str> {
        self.actionbar.as_deref()
    }

    /// 动作栏剩余刻数。
    #[must_use]
    pub const fn actionbar_remaining_ticks(&self) -> u64 {
        self.actionbar_remaining_ticks
    }
}
