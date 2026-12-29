//! 无障碍实时音效字幕状态机：从 `Play` 指令推导左右声源方位并维护有界字幕缓冲。
//!
//! 纯规则数据结构，不依赖图形库、声卡或墙钟。

use crate::{Channel, Play};
use std::collections::VecDeque;

/// 字幕缓冲最大同时展示条数。
pub const MAX_SUBTITLE_ENTRIES: usize = 6;
/// 单条字幕默认停留时长（毫秒）。
pub const DEFAULT_SUBTITLE_TTL_MS: u32 = 3_000;
/// 判断声源偏左或偏右的最小横向单位分量阈值。
const DIR_DEADZONE: f32 = 0.18;
/// 近身声音（如自己脚步）不标左右箭头，避免误导。
const CENTER_RADIUS: f32 = 1.2;

/// 字幕中的声源水平方位提示。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SubtitleDir {
    /// 声源位于听者左侧，显示 `<`。
    Left,
    /// 声源位于听者正前方、正后方、正中或无方位，不显示箭头。
    Center,
    /// 声源位于听者右侧，显示 `>`。
    Right,
}

impl SubtitleDir {
    /// 根据播放指令的空间向量计算左右方位提示（`NaN`/`Inf` 退回正中）。
    pub fn from_play(play: &Play) -> Self {
        if !play.space.positioned
            || matches!(play.channel, Channel::Ui | Channel::Music)
            || !play.space.distance.is_finite()
            || play.space.distance <= CENTER_RADIUS
        {
            return Self::Center;
        }
        let right = play.space.dir[0];
        if !right.is_finite() {
            return Self::Center;
        }
        if right < -DIR_DEADZONE {
            Self::Left
        } else if right > DIR_DEADZONE {
            Self::Right
        } else {
            Self::Center
        }
    }

    /// 把字幕文案与左右方位箭头拼接为显示字符串。
    pub fn format(self, text: &str) -> String {
        match self {
            Self::Left => format!("< {text}"),
            Self::Center => text.to_owned(),
            Self::Right => format!("{text} >"),
        }
    }
}

/// 一条正在展示的实时音效字幕。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleEntry {
    /// 稳定音效 ID（用于去重刷新）。
    pub id: String,
    /// 语言表键或回退文案。
    pub text: String,
    /// 声源左右方位。
    pub dir: SubtitleDir,
    /// 已展示时长（毫秒）。
    pub age_ms: u32,
    /// 总停留时长（毫秒）。
    pub ttl_ms: u32,
}

impl SubtitleEntry {
    /// 计算用于淡出动画的不透明度（`0.0..=1.0`）；`reduced_motion` 为真时保持 `1.0` 直到到期移除。
    pub fn alpha(&self, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return if self.age_ms < self.ttl_ms { 1.0 } else { 0.0 };
        }
        let remaining = self.ttl_ms.saturating_sub(self.age_ms) as f32;
        if remaining >= 500.0 {
            1.0
        } else {
            (remaining / 500.0).clamp(0.0, 1.0)
        }
    }
}

/// 有界实时字幕队列：同类 ID 去重刷新，超出容量自动淘汰最旧记录。
#[derive(Clone, Debug, Default)]
pub struct SubtitleBuffer {
    entries: VecDeque<SubtitleEntry>,
}

impl SubtitleBuffer {
    /// 记录一次实际播放的音效事件；界面点击与背景配乐默认不上字幕。
    pub fn push_play(&mut self, play: &Play, text: String) {
        if matches!(play.channel, Channel::Ui | Channel::Music) {
            return;
        }
        let dir = SubtitleDir::from_play(play);
        self.push_entry(play.id.clone(), text, dir, DEFAULT_SUBTITLE_TTL_MS);
    }

    /// 显式压入一条字幕条目（同名 `id` 刷新寿命与方位）。
    pub fn push_entry(&mut self, id: String, text: String, dir: SubtitleDir, ttl_ms: u32) {
        let ttl = ttl_ms.max(250);
        if let Some(pos) = self.entries.iter().position(|e| e.id == id) {
            if let Some(mut existing) = self.entries.remove(pos) {
                existing.text = text;
                existing.dir = dir;
                existing.age_ms = 0;
                existing.ttl_ms = ttl;
                self.entries.push_back(existing);
            }
            return;
        }
        while self.entries.len() >= MAX_SUBTITLE_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back(SubtitleEntry {
            id,
            text,
            dir,
            age_ms: 0,
            ttl_ms: ttl,
        });
    }

    /// 推进时间并剔除过期字幕。
    pub fn advance(&mut self, dt_ms: u32) {
        for entry in &mut self.entries {
            entry.age_ms = entry.age_ms.saturating_add(dt_ms);
        }
        self.entries.retain(|e| e.age_ms < e.ttl_ms);
    }

    /// 清空全部字幕。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 读取当前活跃字幕（最旧在前，最新在后）。
    pub fn entries(&self) -> &VecDeque<SubtitleEntry> {
        &self.entries
    }
}

/// 将声音短键映射为无障碍字幕语言键。
pub fn subtitle_lang_key(key: &str) -> Option<String> {
    if key.starts_with("music.") || key.starts_with("click") {
        return None;
    }
    if key.starts_with("horn_call.") || key.starts_with("ambient.") {
        return Some(format!("subtitle.{key}"));
    }
    if let Some((act, mat)) = key.split_once('.') {
        if matches!(act, "step" | "dig" | "break" | "place") {
            return Some(format!("subtitle.{act}.{mat}"));
        }
    }
    if matches!(
        key,
        "land"
            | "splash"
            | "splash_out"
            | "swim"
            | "hurt"
            | "drown"
            | "death"
            | "eat"
            | "rain"
            | "thunder"
            | "horn"
            | "bell"
            | "turbine"
            | "blast.near"
            | "blast.far"
    ) || key.starts_with("machine.")
        || key.starts_with("naval_")
    {
        return Some(format!("subtitle.{key}"));
    }
    None
}
