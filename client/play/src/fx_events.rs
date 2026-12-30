//! 统一表现事件：挖掘、破坏、放置、爆炸、入水出水、水下气泡、进食、受伤死亡与远端破坏差分。
//!
//! 只读结果打包成 `FrameOutput::fx_events`，供音效与粒子系统共用，避免两处重复做状态差分。

mod collect;
#[cfg(test)]
mod tests;

use crate::booms::Boom;
use mw_player::MiningEvent;
use mw_world::{BlockId, BlockPos, Coord};
use std::collections::VecDeque;

/// 远端方块破坏事件最大缓存数。
const MAX_REMOTE_BREAKS: usize = 64;
/// 本地已预测破坏坐标缓存数（用于去重远端确认差分）。
const MAX_LOCAL_BREAKS: usize = 32;

/// 一条本帧表现事件，音效和粒子都从这里读取。
#[derive(Clone, Debug, PartialEq)]
pub enum FxEvent {
    /// 挖掘进行中。
    DigProgress {
        /// 世界坐标（格中心）。
        at: [f64; 3],
        /// 方块标识（若仍在世界内）。
        block: Option<BlockId>,
        /// 方块贴图槽位（用于碎屑）。
        tile: Option<u16>,
        /// 方块注册名（用于音效材质归类）。
        name: String,
        /// 进度 `0..=1`。
        progress: f32,
    },
    /// 方块被破坏（本地、载具/大环空间或远端其他玩家）。
    BlockBreak {
        /// 世界坐标（格中心）。
        at: [f64; 3],
        /// 方块标识。
        block: Option<BlockId>,
        /// 方块贴图槽位（用于碎屑）。
        tile: Option<u16>,
        /// 方块注册名（用于音效材质归类）。
        name: String,
    },
    /// 方块被放置。
    BlockPlace {
        /// 世界坐标（格中心）。
        at: [f64; 3],
        /// 方块标识。
        block: Option<BlockId>,
        /// 方块贴图槽位（用于微尘）。
        tile: Option<u16>,
        /// 方块注册名（用于音效材质归类）。
        name: String,
    },
    /// 爆炸。
    Boom {
        /// 合并后的爆炸数据。里面有一串位置，装在盒子里，别的事件才不跟着变大。
        boom: Box<Boom>,
    },
    /// 玩家进入液体。
    WaterEnter {
        /// 世界坐标（玩家胸口/眼部附近）。
        at: [f64; 3],
        /// 入水速度绝对值。
        speed: f32,
    },
    /// 玩家离开液体。
    WaterExit {
        /// 世界坐标。
        at: [f64; 3],
    },
    /// 头部在水下，口鼻处冒气泡。
    UnderwaterBubble {
        /// 口鼻世界坐标。
        at: [f64; 3],
    },
    /// 进食过程中掉落食物碎屑。
    EatingCrumb {
        /// 嘴前世界坐标。
        at: [f64; 3],
        /// 食物物品键（如 `base:bread`）。
        item_key: String,
        /// 可选的贴图槽位（方块或图标）。
        tile: Option<u16>,
    },
    /// 进食完成。
    EatFinish {
        /// 嘴前世界坐标。
        at: [f64; 3],
        /// 食物物品键。
        item_key: String,
        /// 可选的贴图槽位。
        tile: Option<u16>,
    },
    /// 玩家受伤。
    Hurt {
        /// 玩家位置。
        at: [f64; 3],
        /// 本次扣除的生命点数。
        amount: u32,
        /// 可选的伤害来源世界坐标（米），用于定向受击反馈。
        from: Option<[f64; 3]>,
    },
    /// 玩家死亡。
    Death {
        /// 玩家位置。
        at: [f64; 3],
    },
    /// 生物受击（预留给受击同步接入）。
    ActorHit {
        /// 受击世界坐标。
        at: [f64; 3],
    },
    /// 生物死亡（预留给死亡同步接入）。
    ActorDeath {
        /// 死亡世界坐标。
        at: [f64; 3],
    },
    /// 烟花火箭尾迹粒子。
    FireworkTrail {
        /// 尾迹位置。
        at: [f64; 3],
        /// 归一化 RGB 颜色。
        color: [f32; 3],
    },
    /// 烟花爆裂粒子（支持 16 色与 4 种形态）。
    FireworkBurst {
        /// 爆裂中心位置。
        at: [f64; 3],
        /// 归一化 RGB 颜色。
        color: [f32; 3],
        /// 形态编号：`0` 球形、`1` 星形、`2` 爆裂、`3` 闪烁星簇。
        shape: u8,
        /// 是否带闪烁。
        twinkle: bool,
    },
    /// 海战视听事件（炮口火光与烟、装甲火花/焦烟/断缝、碎片、水柱、进水）。
    Naval(crate::spaces::NavalFxCue),
    /// 钓鱼浮漂落水溅起水花。
    FishingSplash {
        /// 入水世界坐标。
        at: [f64; 3],
        /// 强弱倍率。
        strength: f32,
    },
    /// 咬钩前向浮漂汇聚的水花轨迹粒子。
    FishingTrail {
        /// 轨迹粒子世界坐标。
        at: [f64; 3],
        /// 指向浮漂的初速度（格每秒）。
        vel: [f32; 3],
    },
    /// 鱼咬钩瞬间的猛沉水花与冒泡声。
    FishingBite {
        /// 浮漂世界坐标。
        at: [f64; 3],
    },
    /// 音符盒演奏事件（空间音频与按音高变色的音符粒子共用）。
    NotePlay {
        /// 音符盒中心世界坐标。
        at: [f64; 3],
        /// 乐器或生物头颅短键名（对应音效 `base:note.<voice>`）。
        voice: String,
        /// 半音档位（0..=24）。
        pitch: u8,
        /// 音符粒子 RGB 颜色（`0.0..=1.0`）。
        color: [f32; 3],
    },
}

/// 跨帧去重与事件采集状态，仅服务表现层，不进入存档或模拟状态。
#[derive(Default)]
pub(crate) struct FxState {
    boom_seen: u64,
    pub(crate) last_health: Option<u32>,
    pub(crate) last_hurt_from: Option<[f64; 3]>,
    /// 联机首份体征快照是否已同步；未同步前抑制初始低血量误报。
    pub(crate) vitals_synced: bool,
    /// 联机上一帧的服务端体征是否已倒下，用来认出刚倒下的那一帧。
    pub(crate) remote_down: bool,
    /// 联机已消费的最新服务端受击序号。
    pub(crate) remote_hurt_seq: u64,
    /// 联机已消费的最新服务端音符盒演奏序号。
    pub(crate) remote_note_seq: u64,
    /// 上一帧是否按住攻击键（用于音符盒左键按下沿触发）。
    pub(crate) note_attack_was_held: bool,
    /// 联机新收到的待发射受击表现 `(扣血量, 可选来源坐标)`。
    pub(crate) remote_hurts: Vec<(u32, Option<[f64; 3]>)>,
    last_eating: f32,
    last_eating_key: Option<String>,
    last_mining: Option<(BlockPos, BlockId)>,
    remote_breaks: VecDeque<([Coord; 3], BlockId)>,
    local_breaks: VecDeque<[Coord; 3]>,
    queued: Vec<FxEvent>,
}

impl FxState {
    /// 重置联机体征与受击同步状态（入场、换维、断线或重生时调用）。
    pub(crate) fn reset_remote_hurt(&mut self) {
        self.vitals_synced = false;
        self.remote_hurt_seq = 0;
        self.remote_note_seq = 0;
        self.note_attack_was_held = false;
        self.remote_hurts.clear();
        self.last_hurt_from = None;
        self.last_health = None;
    }
    pub(crate) fn note_local_break(&mut self, cell: [Coord; 3]) {
        self.local_breaks.push_back(cell);
        if self.local_breaks.len() > MAX_LOCAL_BREAKS {
            self.local_breaks.pop_front();
        }
    }

    pub(crate) fn note_remote_break(&mut self, cell: [Coord; 3], block: BlockId) {
        if let Some(pos) = self.local_breaks.iter().position(|c| *c == cell) {
            self.local_breaks.remove(pos);
            return;
        }
        self.remote_breaks.push_back((cell, block));
        if self.remote_breaks.len() > MAX_REMOTE_BREAKS {
            self.remote_breaks.pop_front();
        }
    }

    pub(crate) fn push(&mut self, event: FxEvent) {
        self.queued.push(event);
    }

    #[cfg(test)]
    pub(crate) fn queued_for_test(&self) -> &[FxEvent] {
        &self.queued
    }
}

/// 本帧收集表现事件时传入的只读上下文。
pub(crate) struct FxInputs<'a> {
    pub mining: MiningEvent,
    pub pre_break: Option<(BlockPos, BlockId)>,
    pub placed: Option<BlockPos>,
    pub space_cue: Option<crate::spaces::SpaceBlockCue>,
    pub entered_liquid: bool,
    pub left_liquid: bool,
    pub died: bool,
    pub camera: &'a mw_player::Camera,
}
