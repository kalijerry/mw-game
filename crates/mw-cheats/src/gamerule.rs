//! 强类型、可持久化的 `/gamerule` 注册表与取值校验。
//!
//! 全部 30 条核心沙盒规则均在此登记，单机建档、权威存档域、`/gamerule` 指令与补全共用。
//! `doDaylightCycle` 与 `doWeatherCycle` 不得暂停底层工业模拟时钟 `sim_ms`。

mod codec;
mod spec;
mod table;

pub use codec::{GAMERULES_DOMAIN, GAMERULES_META_KEY};
pub use spec::{find_rule, rule_names, rules_in_group, RuleGroup, RuleKind, RuleSpec, RuleValue};
pub use table::RULE_SPECS;

/// 世界级强类型游戏规则集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gamerules {
    /// 死亡保留背包与装备（默认 `false`）。
    pub keep_inventory: bool,
    /// 自然生成生物（默认 `true`；当前仅登记，待生态生成循环接入）。
    pub do_mob_spawning: bool,
    /// 昼夜视觉相位随时间推进（默认 `true`；关闭只冻结视觉相位，不暂停 `sim_ms`）。
    pub do_daylight_cycle: bool,
    /// 天气随自然周期变化（默认 `true`；关闭不暂停 `sim_ms`）。
    pub do_weather_cycle: bool,
    /// 生物破坏或搬运方块（默认 `true`；当前仅登记，待对应行为接入）。
    pub mob_griefing: bool,
    /// 火焰蔓延与熄灭推进（默认 `true`；当前仅登记，待火焰系统接入）。
    pub do_fire_tick: bool,
    /// 挖掘普通方块是否产生掉落物（默认 `true`）。
    pub do_tile_drops: bool,
    /// 击杀敌怪是否掉落战利品（默认 `true`）。
    pub do_mob_loot: bool,
    /// 饱食充足时是否自然回复生命（默认 `true`）。
    pub natural_regeneration: bool,
    /// 是否允许玩家之间相互伤害（默认 `true`；当前仅登记，待玩家互伤入口接入）。
    pub pvp: bool,
    /// 是否承受坠落伤害（默认 `true`）。
    pub fall_damage: bool,
    /// 是否承受火焰与岩浆伤害（默认 `true`）。
    pub fire_damage: bool,
    /// 是否承受溺水伤害（默认 `true`）。
    pub drowning_damage: bool,
    /// 是否承受霜冻伤害（默认 `true`；当前仅登记，待霜冻伤害源接入）。
    pub freeze_damage: bool,
    /// 方块随机刻速率（默认 `3`，范围 `0..=4096`；当前仅登记）。
    pub random_tick_speed: u32,
    /// 跳过黑夜所需在线入睡玩家百分比（默认 `100`，范围 `0..=100`；`0` 表示一人即可）。
    pub players_sleeping_percentage: u32,
    /// 出生点随机偏移半径（默认 `10`，范围 `0..=1024`；当前仅登记，避免破坏固定出生点契约）。
    pub spawn_radius: u32,
    /// 死亡后是否立即重生（默认 `false`；当前仅登记，待客户端死亡流程联动）。
    pub do_immediate_respawn: bool,
    /// 是否向其他在线玩家播报死亡信息（默认 `true`）。
    pub show_death_messages: bool,
    /// 同格实体挤压伤害阈值（默认 `24`，范围 `0..=256`；当前仅登记）。
    pub max_entity_cramming: u32,
    /// 长期不睡是否触发失眠袭扰（默认 `true`；当前仅登记）。
    pub do_insomnia: bool,
    /// 是否自然生成巡逻队（默认 `true`；当前仅登记）。
    pub do_patrol_spawning: bool,
    /// 是否自然生成行商（默认 `true`；当前仅登记）。
    pub do_trader_spawning: bool,
    /// 岩浆是否支持汇合生成新源头（默认 `false`；当前仅登记）。
    pub lava_source_conversion: bool,
    /// 水是否支持汇合生成新源头（默认 `true`；当前仅登记）。
    pub water_source_conversion: bool,
    /// 炸药是否实际引爆破坏方块与伤人（默认 `true`）。
    pub tnt_explodes: bool,
    /// 命令块执行是否输出日志提示（默认 `true`；当前仅登记，待命令块子单接入）。
    pub command_block_output: bool,
    /// 是否减少客户端调试信息显示（默认 `false`；当前仅登记）。
    pub reduced_debug_info: bool,
    /// 旁观者是否触发新区块生成（默认 `true`；当前仅登记，待旁观模式子单接入）。
    pub spectators_generate_chunks: bool,
    /// 是否显示方向定位栏（默认 `true`；当前仅登记）。
    pub locator_bar: bool,
}

impl Default for Gamerules {
    fn default() -> Self {
        Self {
            keep_inventory: false,
            do_mob_spawning: true,
            do_daylight_cycle: true,
            do_weather_cycle: true,
            mob_griefing: true,
            do_fire_tick: true,
            do_tile_drops: true,
            do_mob_loot: true,
            natural_regeneration: true,
            pvp: true,
            fall_damage: true,
            fire_damage: true,
            drowning_damage: true,
            freeze_damage: true,
            random_tick_speed: 3,
            players_sleeping_percentage: 100,
            spawn_radius: 10,
            do_immediate_respawn: false,
            show_death_messages: true,
            max_entity_cramming: 24,
            do_insomnia: true,
            do_patrol_spawning: true,
            do_trader_spawning: true,
            lava_source_conversion: false,
            water_source_conversion: true,
            tnt_explodes: true,
            command_block_output: true,
            reduced_debug_info: false,
            spectators_generate_chunks: true,
            locator_bar: true,
        }
    }
}

impl Gamerules {
    /// 按规则名（忽略大小写）读取当前取值；未知规则返回 `None`。
    #[must_use]
    pub fn get(&self, name: &str) -> Option<RuleValue> {
        let spec = find_rule(name)?;
        Some(match spec.name {
            "keepInventory" => RuleValue::Bool(self.keep_inventory),
            "doMobSpawning" => RuleValue::Bool(self.do_mob_spawning),
            "doDaylightCycle" => RuleValue::Bool(self.do_daylight_cycle),
            "doWeatherCycle" => RuleValue::Bool(self.do_weather_cycle),
            "mobGriefing" => RuleValue::Bool(self.mob_griefing),
            "doFireTick" => RuleValue::Bool(self.do_fire_tick),
            "doTileDrops" => RuleValue::Bool(self.do_tile_drops),
            "doMobLoot" => RuleValue::Bool(self.do_mob_loot),
            "naturalRegeneration" => RuleValue::Bool(self.natural_regeneration),
            "pvp" => RuleValue::Bool(self.pvp),
            "fallDamage" => RuleValue::Bool(self.fall_damage),
            "fireDamage" => RuleValue::Bool(self.fire_damage),
            "drowningDamage" => RuleValue::Bool(self.drowning_damage),
            "freezeDamage" => RuleValue::Bool(self.freeze_damage),
            "randomTickSpeed" => RuleValue::Int(self.random_tick_speed),
            "playersSleepingPercentage" => RuleValue::Int(self.players_sleeping_percentage),
            "spawnRadius" => RuleValue::Int(self.spawn_radius),
            "doImmediateRespawn" => RuleValue::Bool(self.do_immediate_respawn),
            "showDeathMessages" => RuleValue::Bool(self.show_death_messages),
            "maxEntityCramming" => RuleValue::Int(self.max_entity_cramming),
            "doInsomnia" => RuleValue::Bool(self.do_insomnia),
            "doPatrolSpawning" => RuleValue::Bool(self.do_patrol_spawning),
            "doTraderSpawning" => RuleValue::Bool(self.do_trader_spawning),
            "lavaSourceConversion" => RuleValue::Bool(self.lava_source_conversion),
            "waterSourceConversion" => RuleValue::Bool(self.water_source_conversion),
            "tntExplodes" => RuleValue::Bool(self.tnt_explodes),
            "commandBlockOutput" => RuleValue::Bool(self.command_block_output),
            "reducedDebugInfo" => RuleValue::Bool(self.reduced_debug_info),
            "spectatorsGenerateChunks" => RuleValue::Bool(self.spectators_generate_chunks),
            "locatorBar" => RuleValue::Bool(self.locator_bar),
            _ => unreachable!("every RULE_SPECS entry must be handled in get"),
        })
    }

    /// 按规则名（忽略大小写）写入强类型取值；未知规则或越界报错且不改动原值。
    pub fn set(&mut self, name: &str, value: RuleValue) -> Result<&'static str, String> {
        let spec = find_rule(name).ok_or_else(|| format!("unknown gamerule: {name}"))?;
        let valid = spec.validate(value)?;
        match (spec.name, valid) {
            ("keepInventory", RuleValue::Bool(v)) => self.keep_inventory = v,
            ("doMobSpawning", RuleValue::Bool(v)) => self.do_mob_spawning = v,
            ("doDaylightCycle", RuleValue::Bool(v)) => self.do_daylight_cycle = v,
            ("doWeatherCycle", RuleValue::Bool(v)) => self.do_weather_cycle = v,
            ("mobGriefing", RuleValue::Bool(v)) => self.mob_griefing = v,
            ("doFireTick", RuleValue::Bool(v)) => self.do_fire_tick = v,
            ("doTileDrops", RuleValue::Bool(v)) => self.do_tile_drops = v,
            ("doMobLoot", RuleValue::Bool(v)) => self.do_mob_loot = v,
            ("naturalRegeneration", RuleValue::Bool(v)) => self.natural_regeneration = v,
            ("pvp", RuleValue::Bool(v)) => self.pvp = v,
            ("fallDamage", RuleValue::Bool(v)) => self.fall_damage = v,
            ("fireDamage", RuleValue::Bool(v)) => self.fire_damage = v,
            ("drowningDamage", RuleValue::Bool(v)) => self.drowning_damage = v,
            ("freezeDamage", RuleValue::Bool(v)) => self.freeze_damage = v,
            ("randomTickSpeed", RuleValue::Int(v)) => self.random_tick_speed = v,
            ("playersSleepingPercentage", RuleValue::Int(v)) => {
                self.players_sleeping_percentage = v
            }
            ("spawnRadius", RuleValue::Int(v)) => self.spawn_radius = v,
            ("doImmediateRespawn", RuleValue::Bool(v)) => self.do_immediate_respawn = v,
            ("showDeathMessages", RuleValue::Bool(v)) => self.show_death_messages = v,
            ("maxEntityCramming", RuleValue::Int(v)) => self.max_entity_cramming = v,
            ("doInsomnia", RuleValue::Bool(v)) => self.do_insomnia = v,
            ("doPatrolSpawning", RuleValue::Bool(v)) => self.do_patrol_spawning = v,
            ("doTraderSpawning", RuleValue::Bool(v)) => self.do_trader_spawning = v,
            ("lavaSourceConversion", RuleValue::Bool(v)) => self.lava_source_conversion = v,
            ("waterSourceConversion", RuleValue::Bool(v)) => self.water_source_conversion = v,
            ("tntExplodes", RuleValue::Bool(v)) => self.tnt_explodes = v,
            ("commandBlockOutput", RuleValue::Bool(v)) => self.command_block_output = v,
            ("reducedDebugInfo", RuleValue::Bool(v)) => self.reduced_debug_info = v,
            ("spectatorsGenerateChunks", RuleValue::Bool(v)) => self.spectators_generate_chunks = v,
            ("locatorBar", RuleValue::Bool(v)) => self.locator_bar = v,
            _ => unreachable!("validated rule spec must match field type"),
        }
        Ok(spec.name)
    }

    /// 解析字符串取值并写入规则；返回规范规则名与新取值。
    pub fn parse_and_set(
        &mut self,
        name: &str,
        raw: &str,
    ) -> Result<(&'static str, RuleValue), String> {
        let spec = find_rule(name).ok_or_else(|| format!("unknown gamerule: {name}"))?;
        let parsed = spec.parse_value(raw)?;
        let canonical = self.set(spec.name, parsed)?;
        Ok((canonical, parsed))
    }

    /// 根据同维在线总人数计算跳过黑夜所需的最小入睡人数（至少 1 人）。
    #[must_use]
    pub fn required_sleepers(&self, online_total: usize) -> usize {
        if online_total == 0 {
            return 0;
        }
        if self.players_sleeping_percentage == 0 {
            return 1;
        }
        let num = online_total.saturating_mul(self.players_sleeping_percentage as usize);
        num.div_ceil(100).max(1)
    }
}
