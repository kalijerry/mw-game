//! 纯底座生物生态状态宿主与持久化：生命、繁殖冷却、幼体停长、命名牌与拴绳。
//! 所有时间均为游戏毫秒，状态经 `authority-base-ecology` 域落盘；空世界不写额外字节。

mod ai;
mod attack;
mod canopy;
mod care;
mod farm;
mod fence;
mod interact;
pub(super) mod rules;
mod spawn;
mod step;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_farm;
#[cfg(test)]
mod tests_spawn;
#[cfg(test)]
mod tests_throw;
mod throw;
pub(in crate::authority) mod wire;
mod wool;

pub(in crate::authority) use attack::try_attack;
pub(in crate::authority) use fence::plan_fence_use;
pub(in crate::authority) use interact::try_tend;
#[allow(unused_imports)]
pub(in crate::authority) use rules::{
    accepts_base_breed_item, baby_spec, base_actor_spec, despawn_decision, dist_sq_mm,
    dist_sq_xz_mm, is_base_ecology_kind, is_base_night_mob, is_base_passive_animal,
    should_soft_despawn, spawn_distance_ok, DespawnDecision, BASE_ECOLOGY_SPECS, BREED_RADIUS_MM,
    DESPAWN_HARD_DIST_MM, DESPAWN_SOFT_DIST_MM, LEASH_ITEM, LEASH_MAX_DIST_MM, LOVE_WINDOW_MS,
    MAX_BASE_NIGHT_MOBS, MAX_BASE_PASSIVE_ANIMALS, MAX_NAME_TAG_CHARS, NAME_TAG_ITEM,
    SOFT_DESPAWN_IDLE_MS, SPAWN_INTERVAL_MS, SPAWN_MIN_DIST_MM, STASIS_BLOOM_ITEM,
};
pub(in crate::authority) use throw::{apply_throw, plan_throw, ThrownKind};
pub use wire::EcoActorMeta;

use super::super::combat::MobHit;
use super::base_ecology::{night_mob_spec, passive_animal_spec};
use super::Wildlife;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_runtime::StateStore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 生态元数据存档域名称。
pub(in crate::authority) const DOMAIN: &str = "authority-base-ecology";

/// 拴绳绑定目标（使用 64 位 [`Coord`] 栅栏坐标或牵引者玩家编号）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::authority) enum LeashTarget {
    /// 拴在世界栅栏方块上。
    Fence([Coord; 3]),
    /// 由玩家手持拴绳牵引。
    Holder(u64),
}

/// 单个纯底座生物的持久化扩展状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::authority) struct AnimalRecord {
    /// 稳定生物种类键名。
    pub kind: String,
    /// 当前生命值。
    pub hp: u32,
    /// 幼体出生游戏时刻（毫秒）；成年后置为 `None`。
    #[serde(default)]
    pub born_at_ms: Option<u64>,
    /// 停长金花永久冻结标记（仅对幼体生效）。
    #[serde(default)]
    pub growth_frozen: bool,
    /// 最近一次喂食时刻（毫秒），用于繁殖配对窗口。
    #[serde(default)]
    pub fed_at_ms: Option<u64>,
    /// 最近一次成功繁殖时刻（毫秒）。
    #[serde(default)]
    pub last_bred_at_ms: Option<u64>,
    /// 命名牌自定义名称；非空时受保护且不因超距退场。
    #[serde(default)]
    pub name_tag: Option<String>,
    /// 拴绳关系；存在时受保护且不因超距退场。
    #[serde(default)]
    pub leash: Option<LeashTarget>,
    /// 下次允许攻击的游戏时刻（毫秒）。
    #[serde(default)]
    pub attack_ready_ms: u64,
    /// 爆裂敌怪引信点燃时刻（毫秒）。
    #[serde(default)]
    pub fuse_started_ms: Option<u64>,
    /// 最近一次在 32 格内被玩家看见的游戏时刻（毫秒）。
    #[serde(default)]
    pub last_seen_near_ms: u64,
    /// 绵羊是否已被剪毛。
    #[serde(default)]
    pub sheared: bool,
    /// 绵羊毛色色板编号（0..=15，对应 `WOOL_ITEMS`）。
    #[serde(default)]
    pub wool_color: u8,
    /// 被剪毛绵羊最早可吃草再生羊毛的游戏时刻（毫秒）。
    #[serde(default)]
    pub regrow_at_ms: Option<u64>,
    /// 成年母鸡下次下蛋的游戏时刻（毫秒）。
    #[serde(default)]
    pub next_egg_ms: Option<u64>,
}

/// 枯骨射手飞行中的确定性远程投射记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::authority) struct PendingShot {
    /// 发射敌怪编号。
    pub mob: u64,
    /// 目标玩家编号。
    pub target: u64,
    /// 预计命中的游戏时刻（毫秒）。
    pub deliver_at_ms: u64,
    /// 伤害数值。
    pub damage: u32,
    /// 发射起点坐标（毫米）。
    pub origin_mm: [Coord; 3],
    /// 基础击退初速度（毫米/秒）。
    pub knockback_mm_s: [i32; 3],
}

pub(in crate::authority) use spawn::CellFlags;

/// 纯底座生物生态宿主状态（按维度各存一份）。
#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::authority) struct EcologyHost {
    /// 由当前世界快照和注册表重建，不写入生物域。
    #[serde(skip)]
    canopy: Option<canopy::Canopy>,
    /// 每次持久化字段变动加一。
    pub rev: u64,
    /// 最近推进到的游戏时刻（毫秒）。
    pub last_ms: u64,
    /// 下一次自然刷怪检查时刻（毫秒）。
    pub next_spawn_ms: u64,
    /// 确定性刷怪序号计数器。
    pub spawn_counter: u64,
    /// 确定性投掷序号计数器（鸡蛋孵化判定）。
    #[serde(default)]
    pub throw_counter: u64,
    /// 确定性下蛋计时序号计数器。
    #[serde(default)]
    pub egg_seq: u64,
    /// 以生物编号为键的生态记录。
    pub records: BTreeMap<u64, AnimalRecord>,
    /// 在途远程投射记录。
    #[serde(default)]
    pub pending_shots: Vec<PendingShot>,
    /// 各玩家近战挥击冷却截止时刻（毫秒）。
    #[serde(skip)]
    pub player_swing_ms: BTreeMap<u64, u64>,
    /// 待交由 `mob_hits` 消费的命中队列。
    #[serde(skip)]
    pub pending_hits: Vec<MobHit>,
}

/// 喂食繁殖执行结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::authority) enum BreedResult {
    /// 未追踪目标或非被动动物。
    Ignored,
    /// 目标仍处于幼体阶段或冷却期内。
    NotReady,
    /// 已喂食，等待附近另一只同种成年个体进入发情窗口。
    Fed,
    /// 已与伴侣配对成功并产出幼体，附带伴侣编号。
    Bred { partner: u64 },
}

impl EcologyHost {
    /// 从存档打开生态宿主；缺省时返回空默认状态。
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        match store.read_state(DOMAIN)? {
            Some(bytes) => Self::decode(&bytes),
            None => Ok(Self::default()),
        }
    }

    /// 若有状态则编码写入存档；空状态跳过写入以保持空白世界字节不变。
    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if !self.is_empty() {
            store.write_state(DOMAIN, &self.encode())?;
        }
        Ok(())
    }

    /// 判断是否仍处于空白默认状态。
    pub(in crate::authority) fn is_empty(&self) -> bool {
        self.rev == 0 && self.records.is_empty() && self.pending_shots.is_empty()
    }

    /// 序列化为确定性 JSON 字节。
    pub(in crate::authority) fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("only strings, integers and arrays")
    }

    /// 从 JSON 字节解码生态状态。
    pub(in crate::authority) fn decode(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))
    }

    /// 为尚未记录的纯底座生物建立初始生态记录。
    pub(in crate::authority) fn adopt(&mut self, id: u64, kind: &str, now_ms: u64) -> bool {
        if self.records.contains_key(&id) {
            return false;
        }
        let max_hp = night_mob_spec(kind)
            .map(|s| s.max_hp)
            .or_else(|| passive_animal_spec(kind).map(|s| s.max_hp));
        let Some(hp) = max_hp else {
            return false;
        };
        self.records.insert(
            id,
            AnimalRecord {
                kind: kind.to_owned(),
                hp,
                born_at_ms: None,
                growth_frozen: false,
                fed_at_ms: None,
                last_bred_at_ms: None,
                name_tag: None,
                leash: None,
                attack_ready_ms: now_ms,
                fuse_started_ms: None,
                last_seen_near_ms: now_ms,
                sheared: false,
                wool_color: 0,
                regrow_at_ms: None,
                next_egg_ms: None,
            },
        );
        self.rev = self.rev.wrapping_add(1);
        true
    }

    /// 移除已销毁生物的记录。
    pub(in crate::authority) fn remove(&mut self, id: u64) {
        if self.records.remove(&id).is_some() {
            self.rev = self.rev.wrapping_add(1);
        }
        self.pending_shots.retain(|s| s.mob != id);
    }

    /// 扣减生命并返回剩余生命；未知个体返回 `None`。
    pub(in crate::authority) fn apply_damage(&mut self, id: u64, dmg: u32) -> Option<u32> {
        let rec = self.records.get_mut(&id)?;
        rec.hp = rec.hp.saturating_sub(dmg);
        self.rev = self.rev.wrapping_add(1);
        Some(rec.hp)
    }

    /// 压入待结算命中，超出 [`MAX_PENDING_HITS`] 时丢弃最旧记录。
    pub(in crate::authority) fn push_hit(&mut self, hit: MobHit) {
        if self.pending_hits.len() >= MAX_PENDING_HITS {
            let drop_n = self.pending_hits.len() + 1 - MAX_PENDING_HITS;
            self.pending_hits.drain(0..drop_n);
        }
        self.pending_hits.push(hit);
    }

    /// 排空本拍待结算的敌怪命中队列。
    pub(in crate::authority) fn take_hits(&mut self) -> Vec<MobHit> {
        std::mem::take(&mut self.pending_hits)
    }
}

/// 单维度待消费敌怪命中队列上限（与战斗包对齐，防无人消费时无界增长）。
pub(in crate::authority) const MAX_PENDING_HITS: usize = 256;

impl Wildlife {
    /// 只读访问纯底座生态宿主。
    pub(in crate::authority) fn ecology(&self) -> &EcologyHost {
        &self.ecology
    }

    /// 可写访问纯底座生态宿主。
    pub(in crate::authority) fn ecology_mut(&mut self) -> &mut EcologyHost {
        &mut self.ecology
    }

    /// 按当前天气与昼夜给出天空光扣减值（纯底座生态光照采样复用）。
    pub(in crate::authority) fn sky_light_penalty(&self) -> u8 {
        use mw_mod_environment::EnvironmentRead;
        let view = self.env.env().view(self.env.weather());
        if view.is_night {
            15
        } else {
            view.sky_light_penalty
        }
    }
}
