//! 无障碍实时音效字幕宿主：消费实际播出的 `Play` 事件并本地化字幕文本。

use mw_audio::{subtitle_lang_key, Play, SubtitleBuffer, SubtitleEntry};
use std::collections::VecDeque;

/// 桌面端字幕状态包装。
#[derive(Default)]
pub(super) struct SubtitleHost {
    enabled: bool,
    buffer: SubtitleBuffer,
}

impl SubtitleHost {
    /// 更新字幕开关；关闭时立即清空缓存避免残留旧条目。
    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.buffer.clear();
        }
    }

    /// 吸收一批已播出的音效指令并推进字幕生命周期。
    pub(super) fn ingest_and_advance(&mut self, played: Vec<Play>, dt_ms: u32) {
        if !self.enabled {
            self.buffer.clear();
            return;
        }
        self.buffer.advance(dt_ms);
        for play in played {
            let Some(lang_key) = subtitle_lang_key(&play.key) else {
                continue;
            };
            let text = mw_ui::i18n::tr(&lang_key);
            let shown = if text == lang_key {
                play.sound
                    .map(|s| s.name())
                    .unwrap_or_else(|| play.key.clone())
            } else {
                text
            };
            self.buffer.push_play(&play, shown);
        }
    }

    /// 读取当前待绘制字幕列表。
    pub(super) fn entries(&self) -> &VecDeque<SubtitleEntry> {
        self.buffer.entries()
    }
}
