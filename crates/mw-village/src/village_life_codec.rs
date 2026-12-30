//! 村民作息、床铺/工位认领、繁殖冷却与傀儡守护账本的确定性二进制编解码。
//!
//! 本模块只负责纯数据账本与字节流互转，全部坐标使用 64 位 [`Coord`]，
//! 条目按 [`BTreeMap`] 严格升序写入，保证跨平台与重复序列化结果一致。

mod records;
mod wire;

use std::collections::BTreeMap;

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

use crate::village_styles::VillageStyle;
use crate::villager_life::{should_spawn_iron_golem, try_breed, GolemSpawnCtx, LifeRecord};

use records::{decode_ledger, encode_ledger};
pub use wire::{LifeCodecError, LIFE_LEDGER_MAGIC, LIFE_LEDGER_VERSION};

/// 单个村庄账本允许记录的村民上限。
pub const MAX_VILLAGERS_PER_LEDGER: usize = 4096;
/// 单个村庄账本允许记录的傀儡上限。
pub const MAX_GOLEMS_PER_LEDGER: usize = 512;
/// 村民繁殖后的默认冷却时间（游戏毫秒）。
pub const DEFAULT_BREED_COOLDOWN_MS: u64 = 300_000;

/// 守护傀儡类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GolemKind {
    /// 铁傀儡。
    Iron,
    /// 雪傀儡。
    Snow,
}

impl GolemKind {
    /// 全部傀儡类型，顺序固定。
    pub const ALL: [Self; 2] = [Self::Iron, Self::Snow];

    /// 返回稳定字节标签。
    pub const fn tag(self) -> u8 {
        match self {
            Self::Iron => 0,
            Self::Snow => 1,
        }
    }

    /// 由字节标签还原傀儡类型。
    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::Iron),
            1 => Some(Self::Snow),
            _ => None,
        }
    }
}

/// 单个傀儡的守护登记信息。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GolemRecord {
    /// 傀儡实体唯一编号。
    pub id: u64,
    /// 傀儡类型。
    pub kind: GolemKind,
    /// 巡护锚点世界格坐标。
    pub home: [Coord; 3],
    /// 生成时的游戏时刻（毫秒）。
    pub spawned_ms: u64,
    /// 是否由玩家手动搭建召唤。
    pub player_built: bool,
    /// 巡护半径（格）。
    pub patrol_radius: u32,
    /// 当前生命值。
    pub hp: u16,
    /// 最近一次交战的游戏时刻（毫秒）。
    pub last_engaged_ms: Option<u64>,
}

/// 附带繁殖冷却与日作息标记的村民状态记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VillagerLifeEntry {
    /// 床铺、工位、职业、食物与补货状态。
    pub record: LifeRecord,
    /// 繁殖冷却结束时刻（游戏毫秒）；为空表示当前无冷却。
    pub breed_cooldown_until_ms: Option<u64>,
    /// 最近一次完成夜间睡眠的游戏日。
    pub last_sleep_day: Option<u64>,
    /// 最近一次参加午后铜钟聚会的游戏日。
    pub last_gather_day: Option<u64>,
}

impl VillagerLifeEntry {
    /// 创建一位无冷却、未记录日作息的成年村民条目。
    pub fn new_adult(id: u64) -> Self {
        Self {
            record: LifeRecord::new_adult(id),
            breed_cooldown_until_ms: None,
            last_sleep_day: None,
            last_gather_day: None,
        }
    }

    /// 判断当前游戏时刻是否已脱离繁殖冷却。
    pub const fn can_breed_at(&self, now_ms: u64) -> bool {
        match self.breed_cooldown_until_ms {
            None => true,
            Some(until) => now_ms >= until,
        }
    }

    /// 启动繁殖冷却（饱和加法防止溢出）。
    pub fn start_breed_cooldown(&mut self, now_ms: u64, duration_ms: u64) {
        self.breed_cooldown_until_ms = Some(now_ms.saturating_add(duration_ms));
    }
}

/// 村庄作息与傀儡守护总账本。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VillageLifeLedger {
    /// 村庄唯一编号。
    pub village_id: u64,
    /// 村庄建筑风格。
    pub style: VillageStyle,
    /// 中心铜钟世界格坐标。
    pub bell_anchor: Option<[Coord; 3]>,
    /// 上一次自然生成铁傀儡的游戏时刻（毫秒）。
    pub last_iron_golem_spawn_ms: Option<u64>,
    /// 村民状态表（按编号升序）。
    pub villagers: BTreeMap<u64, VillagerLifeEntry>,
    /// 傀儡守护表（按编号升序）。
    pub golems: BTreeMap<u64, GolemRecord>,
}

impl VillageLifeLedger {
    /// 创建一座空的村庄作息与守护账本。
    pub fn new(village_id: u64, style: VillageStyle, bell_anchor: Option<[Coord; 3]>) -> Self {
        Self {
            village_id,
            style,
            bell_anchor,
            last_iron_golem_spawn_ms: None,
            villagers: BTreeMap::new(),
            golems: BTreeMap::new(),
        }
    }

    /// 插入或覆盖一条村民记录（键以 `entry.record.id` 为准）。
    pub fn upsert_villager(&mut self, entry: VillagerLifeEntry) {
        self.villagers.insert(entry.record.id, entry);
    }

    /// 移除指定编号的村民记录。
    pub fn remove_villager(&mut self, id: u64) -> Option<VillagerLifeEntry> {
        self.villagers.remove(&id)
    }

    /// 插入或覆盖一条傀儡记录（键以 `record.id` 为准）。
    pub fn upsert_golem(&mut self, record: GolemRecord) {
        self.golems.insert(record.id, record);
    }

    /// 移除指定编号的傀儡记录。
    pub fn remove_golem(&mut self, id: u64) -> Option<GolemRecord> {
        self.golems.remove(&id)
    }

    /// 统计当前已认领床铺的村民数量。
    pub fn claimed_bed_count(&self) -> u32 {
        self.villagers
            .values()
            .filter(|v| v.record.bed.is_some())
            .count() as u32
    }

    /// 计算剩余空床数量。
    pub fn spare_bed_count(&self, total_beds: u32) -> u32 {
        total_beds.saturating_sub(self.claimed_bed_count())
    }

    /// 判断当前村庄是否满足自然生成铁傀儡的条件。
    pub fn can_spawn_iron_golem(
        &self,
        now_ms: u64,
        panicked: bool,
        gathering: bool,
        golem_nearby: bool,
    ) -> bool {
        let ctx = GolemSpawnCtx {
            villager_count: self.villagers.len() as u32,
            has_claimed_beds: self.claimed_bed_count() > 0,
            panicked,
            gathering,
            golem_nearby,
            now_ms,
            last_spawn_ms: self.last_iron_golem_spawn_ms,
        };
        should_spawn_iron_golem(&ctx)
    }

    /// 在冷却与空床校验通过后尝试繁殖一对村民，并登记幼年村民与双亲冷却。
    pub fn try_breed_pair(
        &mut self,
        a_id: u64,
        b_id: u64,
        total_beds: u32,
        child_id: u64,
        now_ms: u64,
        cooldown_ms: u64,
    ) -> Option<u64> {
        if a_id == b_id || self.villagers.contains_key(&child_id) {
            return None;
        }
        let spare = self.spare_bed_count(total_beds);
        let ready = {
            let a = self.villagers.get(&a_id)?;
            let b = self.villagers.get(&b_id)?;
            a.can_breed_at(now_ms) && b.can_breed_at(now_ms)
        };
        if !ready {
            return None;
        }
        let mut a_rec = self.villagers.get(&a_id)?.record.clone();
        let mut b_rec = self.villagers.get(&b_id)?.record.clone();
        let child_rec = try_breed(&mut a_rec, &mut b_rec, spare, child_id)?;
        if let Some(a) = self.villagers.get_mut(&a_id) {
            a.record = a_rec;
            a.start_breed_cooldown(now_ms, cooldown_ms);
        }
        if let Some(b) = self.villagers.get_mut(&b_id) {
            b.record = b_rec;
            b.start_breed_cooldown(now_ms, cooldown_ms);
        }
        self.villagers.insert(
            child_id,
            VillagerLifeEntry {
                record: child_rec,
                breed_cooldown_until_ms: None,
                last_sleep_day: None,
                last_gather_day: None,
            },
        );
        Some(child_id)
    }

    /// 将账本确定性编码为紧凑小端字节流。
    pub fn encode_binary(&self) -> Vec<u8> {
        encode_ledger(self)
    }

    /// 从小端字节流严格解码账本，拒绝截断、尾随字节、非法标签与乱序编号。
    pub fn decode_binary(bytes: &[u8]) -> Result<Self, LifeCodecError> {
        decode_ledger(bytes)
    }
}
