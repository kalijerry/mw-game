//! 混音器的单独静音集合、最近听到列表与试听接口。

use super::*;
use crate::Space;

/// 最近听到列表的容量上限（足够容纳全部内置音效及常见扩展音效）。
pub const MAX_RECENT_SOUNDS: usize = 128;

/// 试听被音量或失焦静音拦截的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewBlocked {
    /// 窗口失焦且开启了失焦静音。
    Unfocused,
    /// 总音量为 0。
    MasterZero,
    /// 该声音所属分类的音量为 0。
    ChannelZero(Channel),
}

impl Mixer {
    /// 整体替换单独静音的声音 ID 集合。
    pub fn set_muted_sounds<I, S>(&mut self, ids: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.muted = ids
            .into_iter()
            .map(|id| id.as_ref().trim().to_owned())
            .filter(|id| !id.is_empty())
            .collect();
    }

    /// 设置单个声音 ID 的静音状态。
    pub fn set_sound_muted(&mut self, id: &str, muted: bool) {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return;
        }
        if muted {
            self.muted.insert(trimmed.to_owned());
        } else {
            self.muted.remove(trimmed);
        }
    }

    /// 判断某个声音 ID 是否处于单独静音状态。
    pub fn is_sound_muted(&self, id: &str) -> bool {
        self.muted.contains(id)
    }

    /// 读取当前单独静音的声音 ID 集合。
    pub fn muted_sounds(&self) -> &BTreeSet<String> {
        &self.muted
    }

    /// 清空全部单独静音设置。
    pub fn clear_muted_sounds(&mut self) {
        self.muted.clear();
    }

    /// 返回最近听到的声音 ID（最近排最前，包含被单独静音的声音）。
    pub fn recent_sounds(&self) -> Vec<String> {
        self.recent.iter().map(|(id, _)| id.clone()).collect()
    }

    /// 返回最近听到的声音 ID 与其通道（最近排最前，包含被单独静音的声音）。
    pub fn recent_entries(&self) -> Vec<(String, Channel)> {
        self.recent.iter().cloned().collect()
    }

    /// 最近听到列表的变更序号，宿主据此按需同步给界面。
    pub fn recent_rev(&self) -> u64 {
        self.recent_rev
    }

    /// 记录一次听到的声音（已静音的声音也会记录，并提到队首）。
    pub(super) fn record_recent(&mut self, id: &str, channel: Channel) {
        if self
            .recent
            .front()
            .is_some_and(|(cur, ch)| cur == id && *ch == channel)
        {
            return;
        }
        if let Some(pos) = self.recent.iter().position(|(cur, _)| cur == id) {
            self.recent.remove(pos);
        }
        self.recent.push_front((id.to_owned(), channel));
        self.recent.truncate(MAX_RECENT_SOUNDS);
        self.recent_rev = self.recent_rev.wrapping_add(1);
    }

    /// 检查当前音量与聚焦状态是否会阻止指定通道的试听。
    pub fn preview_block(&self, channel: Channel) -> Option<PreviewBlocked> {
        if !self.focused && self.mute_unfocused {
            return Some(PreviewBlocked::Unfocused);
        }
        if clamp_unit(self.master) <= 0.001 {
            return Some(PreviewBlocked::MasterZero);
        }
        if clamp_unit(self.channel_volume(channel)) <= 0.001 {
            return Some(PreviewBlocked::ChannelZero(channel));
        }
        if self.effective_gain(channel) <= 0.001 {
            return Some(
                if clamp_unit(self.master) <= clamp_unit(self.channel_volume(channel)) {
                    PreviewBlocked::MasterZero
                } else {
                    PreviewBlocked::ChannelZero(channel)
                },
            );
        }
        None
    }

    /// 构造一条试听播放指令：忽略单独静音、冷却、发声上限与距离衰减，但遵守总音量与分类音量。
    ///
    /// 试听不改写冷却、发声数或最近听到列表，避免列表顺序在点击时跳动。
    pub fn submit_preview(
        &mut self,
        id: &str,
        fallback_channel: Channel,
    ) -> Result<Play, PreviewBlocked> {
        let sound = Sound::from_id(id);
        let channel = self.registry.get(id).map_or_else(
            || sound.map_or(fallback_channel, Sound::channel),
            |d| d.channel,
        );
        if let Some(reason) = self.preview_block(channel) {
            return Err(reason);
        }
        let volume = self.effective_gain(channel).min(1.0);
        self.counter += 1;
        let file = self.pick_file(id);
        let key = id.strip_prefix("base:").unwrap_or(id).to_owned();
        Ok(Play {
            sound,
            id: id.to_owned(),
            key,
            channel,
            file,
            at: None,
            volume,
            pitch: 1.0,
            space: Space::default(),
        })
    }

    /// 按声音 ID 试听并交给后端；若被总音量、分类音量或失焦静音挡住则返回具体原因。
    pub fn preview_id(
        &mut self,
        id: &str,
        fallback_channel: Channel,
        backend: &mut dyn Backend,
    ) -> Result<Play, PreviewBlocked> {
        let play = self.submit_preview(id, fallback_channel)?;
        backend.play(&play);
        Ok(play)
    }
}
