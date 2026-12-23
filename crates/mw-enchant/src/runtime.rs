//! 铭刻附魔运行期状态：工具过热/修补/免耗、护甲冷却/迟滞与临时方块超时还原。
//!
//! 全部状态为纯整数结构，不写入 `ItemData`，零浮点、零墙钟、零外部依赖。

use crate::hooks::is_enchant_active;

/// `curse_overheat` 触发过热的连续挖掘方块阈值。
pub const OVERHEAT_STREAK_LIMIT: u8 = 8;
/// `curse_overheat` 判定连续挖掘与停手散热的间隔毫秒。
pub const OVERHEAT_GAP_MS: u64 = 1_500;
/// `curse_overheat` 过热持续时长毫秒。
pub const OVERHEAT_DURATION_MS: u64 = 4_000;
/// `curse_overheat` 过热期间的采掘速度倍率（千分比）。
pub const OVERHEAT_SPEED_PERMILLE: i32 = 500;
/// `MoltenMagnet` 共鸣每多少次耐磨消耗免除 1 点。
pub const MOLTEN_FREE_WEAR_INTERVAL: u8 = 6;
/// `frost_stride` / `magma_walk` 临时方块还原时长毫秒。
pub const TEMP_BLOCK_TTL_MS: u64 = 6_000;
/// `thorn_shell` 近战反伤冷却毫秒。
pub const THORN_COOLDOWN_MS: u64 = 1_000;
/// `WindGlide` 共鸣额外提供的安全坠落高度（格）。
pub const WIND_GLIDE_SAFE_FALL_BONUS: u32 = 3;
/// `WindGlide` 共鸣疾跑腾空时的下落速度封顶（格/秒，定点毫米/秒）。
pub const WIND_GLIDE_FALL_CAP_MM_S: u32 = 2_800;
/// `ThornShock` 共鸣反震脉冲伤害占受击原始伤害的千分比。
pub const THORN_SHOCK_DAMAGE_PERMILLE: u32 = 300;
/// `ThornShock` 共鸣脉冲半径（格）。
pub const THORN_SHOCK_RADIUS: u32 = 3;
/// `curse_greed` 每次挖掘触发的额外饱食消耗点数。
pub const GREED_EXHAUST_COST: u32 = 1;

/// 工具侧的轻量运行期状态（挂在玩家/宿主上，不写入 `ItemData`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolRuntimeState {
    /// `dig_mend` 累计有效采掘次数。
    pub dig_mend_count: u8,
    /// `MoltenMagnet` 累计磨损触发次数。
    pub molten_wear_count: u8,
    /// `curse_overheat` 当前连续挖掘计数。
    pub overheat_streak: u8,
    /// 上一次使用带 `curse_overheat` 工具挖掘的游戏毫秒。
    pub last_mine_ms: u64,
    /// `curse_overheat` 过热结束的游戏毫秒（`now_ms < overheat_until_ms` 表示过热中）。
    pub overheat_until_ms: u64,
    /// 当前手持工具的 `curse_unstable` 是否处于暂停态。
    pub unstable_suspended: bool,
}

impl ToolRuntimeState {
    /// 记录一次 `dig_mend` 有效采掘；到达间隔时归零并返回 `true`（恢复 1 点耐久）。
    pub fn record_dig_mend(&mut self, interval: u8) -> bool {
        if interval == 0 {
            return false;
        }
        self.dig_mend_count = self.dig_mend_count.saturating_add(1);
        if self.dig_mend_count >= interval {
            self.dig_mend_count = 0;
            true
        } else {
            false
        }
    }

    /// 记录一次 `MoltenMagnet` 耐磨判定；每满 6 次返回 `true`（免除 1 点耐久）。
    pub fn molten_magnet_skips_wear(&mut self) -> bool {
        self.molten_wear_count = self.molten_wear_count.saturating_add(1);
        if self.molten_wear_count >= MOLTEN_FREE_WEAR_INTERVAL {
            self.molten_wear_count = 0;
            true
        } else {
            false
        }
    }

    /// 停手超过散热间隔或浸水时清零 `curse_overheat` 连续计数（浸水同时提前结束过热）。
    pub fn cool_overheat(&mut self, now_ms: u64, in_water: bool) {
        if in_water {
            self.overheat_streak = 0;
            self.overheat_until_ms = 0;
            return;
        }
        if self.overheat_streak > 0 && now_ms.saturating_sub(self.last_mine_ms) >= OVERHEAT_GAP_MS {
            self.overheat_streak = 0;
        }
    }

    /// 查询当前游戏毫秒是否处于 `curse_overheat` 过热态。
    pub const fn is_overheated(&self, now_ms: u64) -> bool {
        now_ms < self.overheat_until_ms
    }

    /// 记录一次带 `curse_overheat` 工具的有效挖掘。
    ///
    /// 返回 `(newly_overheated, took_burn_damage)`：
    /// 过热期间继续挖掘返回 `took_burn_damage = true`（1 点可防烫伤）。
    pub fn record_overheat_mine(&mut self, now_ms: u64, in_water: bool) -> (bool, bool) {
        if in_water {
            self.cool_overheat(now_ms, true);
            self.last_mine_ms = now_ms;
            return (false, false);
        }
        if self.is_overheated(now_ms) {
            self.last_mine_ms = now_ms;
            return (false, true);
        }
        if self.overheat_streak == 0 || now_ms.saturating_sub(self.last_mine_ms) < OVERHEAT_GAP_MS {
            self.overheat_streak = self.overheat_streak.saturating_add(1);
        } else {
            self.overheat_streak = 1;
        }
        self.last_mine_ms = now_ms;
        if self.overheat_streak >= OVERHEAT_STREAK_LIMIT {
            self.overheat_streak = 0;
            self.overheat_until_ms = now_ms.saturating_add(OVERHEAT_DURATION_MS);
            return (true, false);
        }
        (false, false)
    }

    /// 更新手持工具的 `curse_unstable` 迟滞暂停态并返回当前词条是否激活。
    pub fn update_unstable(&mut self, durability_permille: u16, has_unstable: bool) -> bool {
        let active = is_enchant_active(durability_permille, self.unstable_suspended, has_unstable);
        self.unstable_suspended = has_unstable && !active;
        active
    }
}

/// 护甲侧的轻量运行期状态（挂在玩家/宿主上，不写入 `ItemData`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmorRuntimeState {
    /// `shock_ward` 下次可触发的游戏毫秒。
    pub shock_ready_ms: u64,
    /// `thorn_shell` 下次可触发的游戏毫秒。
    pub thorn_ready_ms: u64,
    /// 四件护甲槽各自的 `curse_unstable` 迟滞暂停态。
    pub unstable_suspended: [bool; 4],
}

impl ArmorRuntimeState {
    /// 尝试触发 `shock_ward` 反震护盾；冷却就绪时写入下次冷却并返回 `true`。
    pub fn try_trigger_shock(&mut self, now_ms: u64, cooldown_ms: u32) -> bool {
        if cooldown_ms == 0 || now_ms < self.shock_ready_ms {
            return false;
        }
        self.shock_ready_ms = now_ms.saturating_add(u64::from(cooldown_ms));
        true
    }

    /// 尝试触发 `thorn_shell` 荆棘反伤；冷却就绪时写入下次冷却并返回 `true`。
    pub fn try_trigger_thorn(&mut self, now_ms: u64) -> bool {
        if now_ms < self.thorn_ready_ms {
            return false;
        }
        self.thorn_ready_ms = now_ms.saturating_add(THORN_COOLDOWN_MS);
        true
    }

    /// 更新第 `slot` 件护甲的 `curse_unstable` 迟滞暂停态并返回当前词条是否激活。
    pub fn update_unstable_slot(
        &mut self,
        slot: usize,
        durability_permille: u16,
        has_unstable: bool,
    ) -> bool {
        let prev = self.unstable_suspended.get(slot).copied().unwrap_or(false);
        let active = is_enchant_active(durability_permille, prev, has_unstable);
        if let Some(flag) = self.unstable_suspended.get_mut(slot) {
            *flag = has_unstable && !active;
        }
        active
    }
}

/// 一格由 `frost_stride` / `magma_walk` 生成的临时方块记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempBlockEntry {
    /// 世界方块坐标。
    pub pos: [i64; 3],
    /// 生成前原本的流体方块编号。
    pub original: u32,
    /// 当前临时凝结的方块编号。
    pub placed: u32,
    /// 超时还原的游戏毫秒。
    pub expires_ms: u64,
}

/// 临时凝结方块超时还原器；还原时只替换仍等于 `placed` 的格，绝不覆写玩家放置物。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TempBlockTracker {
    entries: Vec<TempBlockEntry>,
}

impl TempBlockTracker {
    /// 记录或续期一格临时方块；若该格已登记，保留最初的 `original` 而非临时块本身。
    pub fn place(&mut self, pos: [i64; 3], original: u32, placed: u32, now_ms: u64, ttl_ms: u64) {
        let expires_ms = now_ms.saturating_add(ttl_ms);
        if let Some(e) = self.entries.iter_mut().find(|e| e.pos == pos) {
            if e.placed == placed {
                e.expires_ms = e.expires_ms.max(expires_ms);
                return;
            }
            e.placed = placed;
            e.expires_ms = expires_ms;
            return;
        }
        self.entries.push(TempBlockEntry {
            pos,
            original,
            placed,
            expires_ms,
        });
    }

    /// 取出所有已到期的临时方块记录。宿主仅在世界当前方块仍等于 `placed` 时才写回 `original`。
    pub fn drain_expired(&mut self, now_ms: u64) -> Vec<TempBlockEntry> {
        let mut expired = Vec::new();
        let mut keep = Vec::with_capacity(self.entries.len());
        for entry in self.entries.drain(..) {
            if now_ms >= entry.expires_ms {
                expired.push(entry);
            } else {
                keep.push(entry);
            }
        }
        self.entries = keep;
        expired
    }

    /// 当某格被玩家或外界改写且不再等于临时方块时，立即移除追踪以免后续误还原。
    pub fn on_block_changed(&mut self, pos: [i64; 3], new_block: u32) {
        self.entries
            .retain(|e| e.pos != pos || e.placed == new_block);
    }

    /// 当前追踪的临时方块数量。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 当前是否无追踪中的临时方块。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
