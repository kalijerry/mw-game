//! 设置里的“单独静音…”子页：列出全部内置声音及已听到或已静音的扩展声音。
//!
//! 最近听到的声音排最前（已静音的也会排前）；支持按中文名/英文名/ID 搜索、单行试听、
//! 静音开关与“全部恢复”。页面不依赖音频后端，试听请求交给宿主处理。

mod draw;
mod events;
mod layout;

use crate::settings::audio::SoundChannel;
use crate::settings::Settings;
use crate::ui_audio::UiSound;
use std::collections::{BTreeMap, BTreeSet};

/// 静音列表展示的一条声音元数据（由宿主从 `mw-audio` 填入）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundCatalogItem {
    /// 规范化声音 ID，如 `base:step.stone`。
    pub id: String,
    /// 所属混音通道（供试听与分类提示使用）。
    pub channel: SoundChannel,
    /// 默认中文显示名，如“脚步（石头）”（语言包无条目时回退）。
    pub name: String,
}

impl SoundCatalogItem {
    /// 返回当前界面语言下的展示名；语言包没有对应键时回退到 `name`。
    pub fn display_name(&self) -> String {
        let key = self.id.strip_prefix("base:").unwrap_or(&self.id);
        let lang_key = format!("sound.name.{key}");
        let translated = crate::i18n::tr(&lang_key);
        if translated != lang_key {
            translated
        } else {
            self.name.clone()
        }
    }
}

/// 宿主同步给静音子页的只读声音数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SoundMuteState {
    pub(crate) catalog: Vec<SoundCatalogItem>,
    pub(crate) recent: Vec<(String, SoundChannel)>,
    pub(crate) notice: Option<String>,
}

/// 列表中合并排序后的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SoundRow {
    pub(crate) id: String,
    pub(crate) channel: SoundChannel,
    pub(crate) name: String,
    pub(crate) recent: bool,
    pub(crate) muted: bool,
}

/// 单次输入产生的结果，由 `Menu` 转成设置变更、试听或返回动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MuteOutcome {
    None,
    Changed,
    Preview { id: String, channel: SoundChannel },
    Back,
}

/// 单独静音子页的交互状态。
#[derive(Debug, Default)]
pub struct SoundMutePage {
    pub(crate) search: String,
    pub(crate) search_focus: bool,
    pub(crate) scroll: usize,
    pub(crate) focus: Option<usize>,
    pub(crate) note: String,
    pub(crate) sounds: Vec<UiSound>,
}

impl SoundMutePage {
    /// 取出并清空待播放的界面音效队列。
    pub(crate) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 搜索框是否在接收文字。
    pub fn typing(&self) -> bool {
        self.search_focus
    }

    /// Esc：先退出搜索并清空搜索词；否则返回 `false` 由菜单退回设置页。
    pub fn cancel(&mut self) -> bool {
        if self.search_focus || !self.search.is_empty() {
            self.search_focus = false;
            self.search.clear();
            self.scroll = 0;
            return true;
        }
        false
    }

    /// 构造过滤并按“最近听到优先”排序的声音行列表。
    pub(crate) fn rows(&self, state: &SoundMuteState, s: &Settings) -> Vec<SoundRow> {
        let mut by_id: BTreeMap<String, (SoundCatalogItem, usize)> = BTreeMap::new();
        let mut order = 0usize;
        for item in &state.catalog {
            by_id.entry(item.id.clone()).or_insert_with(|| {
                let idx = order;
                order += 1;
                (item.clone(), idx)
            });
        }
        let mut recent_rank: BTreeMap<String, usize> = BTreeMap::new();
        for (rank, (id, ch)) in state.recent.iter().enumerate() {
            recent_rank.entry(id.clone()).or_insert(rank);
            by_id.entry(id.clone()).or_insert_with(|| {
                let idx = order;
                order += 1;
                (
                    SoundCatalogItem {
                        id: id.clone(),
                        channel: *ch,
                        name: id.clone(),
                    },
                    idx,
                )
            });
        }
        for id in &s.audio.muted_sounds {
            by_id.entry(id.clone()).or_insert_with(|| {
                let idx = order;
                order += 1;
                (
                    SoundCatalogItem {
                        id: id.clone(),
                        channel: SoundChannel::Blocks,
                        name: id.clone(),
                    },
                    idx,
                )
            });
        }

        let needle = self.search.trim().to_lowercase();
        let mut seen = BTreeSet::new();
        let mut out: Vec<(Option<usize>, usize, SoundRow)> = by_id
            .into_values()
            .filter_map(|(item, base_ord)| {
                if !seen.insert(item.id.clone()) {
                    return None;
                }
                let shown = item.display_name();
                if !needle.is_empty()
                    && !shown.to_lowercase().contains(&needle)
                    && !item.name.to_lowercase().contains(&needle)
                    && !item.id.to_lowercase().contains(&needle)
                {
                    return None;
                }
                let rank = recent_rank.get(&item.id).copied();
                let muted = s.audio.is_sound_muted(&item.id);
                Some((
                    rank,
                    base_ord,
                    SoundRow {
                        id: item.id,
                        channel: item.channel,
                        name: shown,
                        recent: rank.is_some(),
                        muted,
                    },
                ))
            })
            .collect();

        out.sort_by(|a, b| match (a.0, b.0) {
            (Some(ra), Some(rb)) => ra.cmp(&rb),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.1.cmp(&b.1),
        });
        out.into_iter().map(|(_, _, row)| row).collect()
    }
}
