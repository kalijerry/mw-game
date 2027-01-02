//! 一帧里要画哪些人、各自手里拿着什么。

use mw_scene::voxel::figure::Person;
use std::collections::BTreeMap;

/// 这一帧要画的玩家。
#[derive(Default)]
pub struct People {
    /// 画面里看得见的：别人，以及第三人称时的自己。
    pub seen: Vec<Person>,
    /// 第一人称时的自己：只投影子、进倒影。
    pub unseen: Option<Person>,
    /// 各人手里东西的键，按 [`Person::id`]，自己是 0。取手持模型用。
    pub holding: BTreeMap<u64, String>,
    /// 同上，左手那件。
    pub off_holding: BTreeMap<u64, String>,
    /// 经观察端允许展示的远端玩家造型标识（缺项/错包/错版本/屏蔽时不含该人）。
    pub outfits: BTreeMap<u64, mw_net::OutfitRef>,
}
