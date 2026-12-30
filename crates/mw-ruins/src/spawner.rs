//! 通用刷怪笼确定性纯底座规则。
//!
//! 本模块不依赖墙钟、线程或客户端渲染，全部世界坐标使用 64 位 [`Coord`] / [`BlockPos`]。

use mw_world::{BlockPos, Coord};
use mw_worldgen::hash::{below, hash3};

/// 通用刷怪笼默认激活半径（格）。
pub const SPAWNER_ACTIVATION_RADIUS: Coord = 16;

const SPAWNER_DELAY_SALT: u32 = 0x5350_574E;

/// 判断玩家位置是否在刷怪笼激活半径内。
///
/// 使用 `i128` 分量差与受控乘加计算平方距离，避免在 [`Coord::MIN`] / [`Coord::MAX`]
/// 边界处发生整数溢出或 panic。
pub fn within_activation_radius(spawner: BlockPos, player: BlockPos, radius: Coord) -> bool {
    if radius < 0 {
        return false;
    }
    let r = i128::from(radius);
    let dx = i128::from(player.x) - i128::from(spawner.x);
    let dy = i128::from(player.y) - i128::from(spawner.y);
    let dz = i128::from(player.z) - i128::from(spawner.z);
    if dx.abs() > r || dy.abs() > r || dz.abs() > r {
        return false;
    }
    // radius <= i64::MAX，因此 r * r <= (2^63 - 1)^2 < i128::MAX，不会溢出。
    let Some(r2) = r.checked_mul(r) else {
        return true;
    };
    let d2 = dx
        .checked_mul(dx)
        .and_then(|x2| dy.checked_mul(dy).and_then(|y2| x2.checked_add(y2)))
        .and_then(|xy| dz.checked_mul(dz).and_then(|z2| xy.checked_add(z2)));
    // d2 为 None 表示真实平方和已超过 i128::MAX >= r2，必然在半径外。
    d2.is_some_and(|sum| sum <= r2)
}

/// 通用刷怪笼配置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnerConfig {
    /// 目标生成实体标识。
    pub entity_kind: String,
    /// 玩家触发刷怪笼工作的球形激活半径（格）。
    pub activation_radius: Coord,
    /// 两次生成之间的最小冷却刻数。
    pub min_delay_ticks: u64,
    /// 两次生成之间的最大冷却刻数。
    pub max_delay_ticks: u64,
    /// 单次最多尝试生成的实体数。
    pub spawn_count: u32,
    /// 周围允许存在的同类实体上限。
    pub max_nearby_entities: u32,
    /// 允许触发生成的最高光照等级。
    pub max_light_level: u8,
    /// 生成位置的水平范围（格）。
    pub spawn_range: Coord,
    /// 默认不可精准采集。
    pub silk_touch_harvestable: bool,
}

impl SpawnerConfig {
    /// 使用默认参数创建指定实体类型的刷怪笼配置。
    pub fn new(entity_kind: impl Into<String>) -> Self {
        Self {
            entity_kind: entity_kind.into(),
            activation_radius: SPAWNER_ACTIVATION_RADIUS,
            min_delay_ticks: 200,
            max_delay_ticks: 800,
            spawn_count: 4,
            max_nearby_entities: 6,
            max_light_level: 7,
            spawn_range: 4,
            silk_touch_harvestable: false,
        }
    }
}

/// 通用刷怪笼单次推进结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpawnerTickOutcome {
    /// 激活半径内无玩家，刷怪笼休眠。
    Inactive,
    /// 局部光照超过上限，本刻抑制生成。
    SuppressedByLight {
        /// 当前局部光照等级。
        light_level: u8,
        /// 配置允许的最高光照等级。
        max_light_level: u8,
    },
    /// 周围实体数已达上限，本刻抑制生成。
    SuppressedByCap {
        /// 当前周围实体数量。
        nearby_entities: u32,
        /// 配置允许的最大数量。
        max_nearby_entities: u32,
    },
    /// 正在冷却倒计时。
    Waiting {
        /// 距下次生成的剩余刻数。
        remaining_ticks: u64,
    },
    /// 本刻完成一次生成。
    Spawned {
        /// 生成的实体标识。
        entity_kind: String,
        /// 实际生成数量（已按剩余容量截断）。
        count: u32,
        /// 下一轮生成的冷却刻数。
        next_delay_ticks: u64,
    },
}

/// 通用刷怪笼运行时确定性状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnerState {
    /// 刷怪笼世界坐标。
    pub pos: BlockPos,
    /// 刷怪笼行为配置。
    pub config: SpawnerConfig,
    /// 距下次生成的剩余刻数。
    pub delay_ticks: u64,
    /// 累计生成轮次序号（用于确定性冷却散列）。
    pub spawn_index: u64,
    /// 冷却散列使用的种子。
    pub seed: i64,
}

impl SpawnerState {
    /// 创建刷怪笼初始状态，初始冷却取 `config.min_delay_ticks`。
    pub fn new(pos: BlockPos, config: SpawnerConfig, seed: i64) -> Self {
        let initial_delay = config.min_delay_ticks;
        Self {
            pos,
            config,
            delay_ticks: initial_delay,
            spawn_index: 0,
            seed,
        }
    }

    /// 创造模式下使用召唤卵切换刷怪类型；非创造模式拒绝修改。
    pub fn switch_entity(&mut self, entity_kind: impl Into<String>, creative_mode: bool) -> bool {
        if !creative_mode {
            return false;
        }
        self.config.entity_kind = entity_kind.into();
        true
    }

    /// 按游戏刻推进刷怪笼状态；仅依赖输入状态与种子。
    pub fn tick(
        &mut self,
        players: &[BlockPos],
        local_light: u8,
        nearby_entities: u32,
        elapsed_ticks: u64,
    ) -> SpawnerTickOutcome {
        let active = players
            .iter()
            .any(|p| within_activation_radius(self.pos, *p, self.config.activation_radius));
        if !active {
            return SpawnerTickOutcome::Inactive;
        }
        if local_light > self.config.max_light_level {
            return SpawnerTickOutcome::SuppressedByLight {
                light_level: local_light,
                max_light_level: self.config.max_light_level,
            };
        }
        if nearby_entities >= self.config.max_nearby_entities {
            return SpawnerTickOutcome::SuppressedByCap {
                nearby_entities,
                max_nearby_entities: self.config.max_nearby_entities,
            };
        }
        self.delay_ticks = self.delay_ticks.saturating_sub(elapsed_ticks);
        if self.delay_ticks > 0 {
            return SpawnerTickOutcome::Waiting {
                remaining_ticks: self.delay_ticks,
            };
        }

        let room = self.config.max_nearby_entities - nearby_entities;
        let count = self.config.spawn_count.min(room);
        let next_delay = self.next_delay();
        self.spawn_index = self.spawn_index.wrapping_add(1);
        self.delay_ticks = next_delay;
        SpawnerTickOutcome::Spawned {
            entity_kind: self.config.entity_kind.clone(),
            count,
            next_delay_ticks: next_delay,
        }
    }

    fn next_delay(&self) -> u64 {
        let min = self.config.min_delay_ticks;
        let max = self.config.max_delay_ticks.max(min);
        let span = max - min;
        if span == 0 {
            return min;
        }
        let h = hash3(
            self.seed,
            SPAWNER_DELAY_SALT,
            self.pos.x,
            self.pos.z,
            self.spawn_index as i64,
        );
        min + below(h, span + 1)
    }
}
