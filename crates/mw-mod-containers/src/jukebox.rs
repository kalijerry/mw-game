//! 唱片机规则：15 张原创唱片目录（信号强度 1–15）、容器接口校验、箱体联动自动轮播与状态编码。
//!
//! 规则纯函数不读墙钟、不碰声卡或地形；所有坐标使用 64 位 [`Coord`]。

mod codec;
mod discs;
pub use codec::{decode_records, encode_records};
pub use discs::{DiscSpec, DISCS};

use mw_items::{ItemRegistry, ItemStack};
use mw_runtime::Coord;

/// 唱片机方块名。
pub const JUKEBOX_BLOCK: &str = "base:jukebox";
/// 唱片机固定槽位数（单槽）。
pub const JUKEBOX_SLOTS: usize = 1;
/// 唱片机音频可听半径（格）。
pub const JUKEBOX_RADIUS: f32 = 48.0;
/// 存档编码版本号。
pub const JUKEBOX_VERSION: u8 = 1;

/// 支持联动自动循环播放列表的上方箱体方块名。
pub const PLAYLIST_CHESTS: [&str; 3] = ["base:chest", "base:chest_copper", "base:chest_trapped"];

pub(super) const FLAG_PLAYING: u8 = 1 << 0;
pub(super) const FLAG_FINISHED: u8 = 1 << 1;
pub(super) const FLAG_PLAYLIST: u8 = 1 << 2;
pub(super) const FLAG_MANUAL_STOP: u8 = 1 << 3;
pub(super) const FLAG_MASK: u8 = FLAG_PLAYING | FLAG_FINISHED | FLAG_PLAYLIST | FLAG_MANUAL_STOP;

/// 单台唱片机的运行与持久化状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JukeboxState {
    /// 当前曲目编号（0 为空或未选择，1..=15 对应 [`DISCS`]）。
    pub track: u8,
    /// 下一首预告曲目编号（0 为无，1..=15 对应 [`DISCS`]）。
    pub next_track: u8,
    /// 是否正在播放（播放中输出 `track` 强度信号，并禁止漏斗抽走）。
    pub playing: bool,
    /// 直接插入模式下是否已播完（播完停止重播，允许漏斗从下方抽走）。
    pub finished: bool,
    /// 当前曲目是否借自正上方箱体（播完归还原槽并轮播下一首）。
    pub playlist: bool,
    /// 玩家手动弹出后暂缓自动从箱体拉盘，待箱内操作或再次右键恢复。
    pub manual_stop: bool,
    /// 当前曲目开始播放的游戏时刻（毫秒）。
    pub start_ms: u64,
    /// 借出唱片的箱体原槽位下标。
    pub source_slot: u16,
    /// 联动箱体坐标（64 位 `Coord`）。
    pub chest_pos: [Coord; 3],
}

impl JukeboxState {
    /// 构造刚从直接插入/漏斗/投掷器开始播放的状态。
    pub fn play_direct(track: u8, now_ms: u64, next_track: u8) -> Self {
        Self {
            track,
            next_track,
            playing: true,
            finished: false,
            playlist: false,
            manual_stop: false,
            start_ms: now_ms,
            source_slot: 0,
            chest_pos: [0; 3],
        }
    }

    /// 构造从上方箱体借出并开始播放的状态。
    pub fn play_from_chest(
        track: u8,
        now_ms: u64,
        chest_pos: [Coord; 3],
        source_slot: usize,
        next_track: u8,
    ) -> Self {
        Self {
            track,
            next_track,
            playing: true,
            finished: false,
            playlist: true,
            manual_stop: false,
            start_ms: now_ms,
            source_slot: u16::try_from(source_slot).unwrap_or(0),
            chest_pos,
        }
    }

    /// 玩家手动停止/弹出后的静默状态。
    pub fn stopped(manual_stop: bool, next_track: u8) -> Self {
        Self {
            track: 0,
            next_track,
            playing: false,
            finished: false,
            playlist: false,
            manual_stop,
            start_ms: 0,
            source_slot: 0,
            chest_pos: [0; 3],
        }
    }

    /// 当前应向比较器/信号电路输出的模拟强度（播放中 1–15，否则 `None`）。
    pub fn signal(&self) -> Option<u8> {
        (self.playing && (1..=15).contains(&self.track)).then_some(self.track)
    }

    /// 在游戏时刻 `now_ms` 是否已播完当前曲目。
    pub fn is_due(&self, now_ms: u64) -> bool {
        let Some(dur) = disc_duration_ms(self.track) else {
            return false;
        };
        self.playing && now_ms.saturating_sub(self.start_ms) >= u64::from(dur)
    }

    pub(super) fn flags(&self) -> u8 {
        (u8::from(self.playing) * FLAG_PLAYING)
            | (u8::from(self.finished) * FLAG_FINISHED)
            | (u8::from(self.playlist) * FLAG_PLAYLIST)
            | (u8::from(self.manual_stop) * FLAG_MANUAL_STOP)
    }
}

/// 按物品键查找唱片规格。
pub fn disc_by_key(key: &str) -> Option<&'static DiscSpec> {
    DISCS.iter().find(|d| d.key == key)
}

/// 按曲目编号（1..=15）查找唱片规格。
pub fn disc_by_track(track: u8) -> Option<&'static DiscSpec> {
    let idx = usize::from(track.checked_sub(1)?);
    DISCS.get(idx)
}

/// 物品键是否为音乐唱片。
pub fn is_music_disc(key: &str) -> bool {
    disc_by_key(key).is_some()
}

/// 物品键对应的比较器信号强度（1–15）。
pub fn disc_signal(key: &str) -> Option<u8> {
    disc_by_key(key).map(|d| d.track)
}

/// 曲目编号对应的播放时长（毫秒）。
pub fn disc_duration_ms(track: u8) -> Option<u32> {
    disc_by_track(track).map(|d| d.duration_ms)
}

/// 方块名是否为支持播放列表联动的箱体（储物箱、铜箱、陷阱箱）。
pub fn is_playlist_chest(block_name: &str) -> bool {
    PLAYLIST_CHESTS.contains(&block_name)
}

/// 容器接口准入：唱片机仅在空槽时接受单张音乐唱片。
pub fn can_insert_disc(
    slots: &[Option<ItemStack>],
    stack: &ItemStack,
    items: &ItemRegistry,
) -> bool {
    slots.first().is_some_and(Option::is_none)
        && stack.count > 0
        && stack.data.is_none()
        && is_music_disc(&items.get(stack.item).key)
}

/// 从 `slots` 选出 `after` 之后的下一张唱片槽位与曲目编号（循环回绕）。
pub fn pick_next_disc_slot(
    slots: &[Option<ItemStack>],
    after: Option<usize>,
    items: &ItemRegistry,
) -> Option<(usize, u8)> {
    let n = slots.len();
    if n == 0 {
        return None;
    }
    let start = after.map_or(0, |i| (i + 1) % n);
    for step in 0..n {
        let idx = (start + step) % n;
        let Some(stack) = slots[idx] else { continue };
        if stack.data.is_some() {
            continue;
        }
        if let Some(track) = disc_signal(&items.get(stack.item).key) {
            return Some((idx, track));
        }
    }
    None
}

/// 预告下一首曲目编号：若当前已借出唱片，则在箱内余下槽位按顺序回绕查找；无则回当前曲目（单曲循环）或 0。
pub fn peek_next_track(
    slots: &[Option<ItemStack>],
    after: Option<usize>,
    fallback_track: u8,
    items: &ItemRegistry,
) -> u8 {
    pick_next_disc_slot(slots, after, items).map_or(fallback_track, |(_, track)| track)
}

/// 唱片播完归还箱体的目标槽位：优先回原槽 `preferred`，已被占则找首个空槽，全满返回 `None`。
pub fn return_disc_slot(slots: &[Option<ItemStack>], preferred: usize) -> Option<usize> {
    if slots.get(preferred).is_some_and(Option::is_none) {
        return Some(preferred);
    }
    slots.iter().position(Option::is_none)
}

#[cfg(test)]
mod tests;
