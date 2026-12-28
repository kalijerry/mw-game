//! 版本里除配方和任务以外的设置：终局目标和规则开关。

use std::sync::OnceLock;

use serde::Deserialize;

/// 一个版本的 `edition.json`。没写的项取默认值，也就是完整版的行为；不认识的键报错。
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// 终局任务的标识：完成它算通关。`None` 表示沿用玩法自己的通关条件。
    pub goal: Option<String>,
    /// 规则开关。
    pub rules: Rules,
}

/// 按版本开关的规则。要加一项时在这里加字段，默认值必须等于现在完整版的行为。
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    /// 按住键的连锁挖掘；数值见 `mw_actions::chain::ChainRules::ON`。
    pub chain_mining: bool,
    /// 交流母线不按长度降容，见 `mw_power::convert::AcRule`。
    pub flat_busbars: bool,
    /// 油井不接集油站、不配注水站也不减产，见 `mw_fluidfield::gathering`。
    pub free_gathering: bool,
    /// 矿井不分层限产、不用房柱法，深部只在垫了充填料时挖。
    pub simple_mining: bool,
    /// 拆树叶时固定的一部分格子一定掉树苗，见 `mw_sandbox::mapping::floor_sapling`。
    pub sapling_floor: bool,
    /// 机柜里的服务器用到底，不退出退役整机。
    pub keep_servers: bool,
    /// 草方块上不画装饰草：虚空开局里草要过筛得来，不能看着满地都是却拔不到。
    pub bare_ground: bool,
    /// 不显示左上角通用的开局目标，引导只看任务书。
    pub quests_only: bool,
}

pub(super) const LIGHT_JSON: &str = include_str!("../../data/editions/light/edition.json");

pub(super) const SKY_JSON: &str = include_str!("../../data/editions/sky/edition.json");

pub(super) fn parse(json: &str) -> Result<Settings, serde_json::Error> {
    serde_json::from_str(json)
}

pub(super) fn full() -> &'static Settings {
    static FULL: OnceLock<Settings> = OnceLock::new();
    FULL.get_or_init(Settings::default)
}

pub(super) fn light() -> &'static Settings {
    static LIGHT: OnceLock<Settings> = OnceLock::new();
    // 写错的文件由本包测试拦下，这里不会走到默认值。
    LIGHT.get_or_init(|| parse(LIGHT_JSON).unwrap_or_default())
}

pub(super) fn sky() -> &'static Settings {
    static SKY: OnceLock<Settings> = OnceLock::new();
    SKY.get_or_init(|| parse(SKY_JSON).unwrap_or_default())
}
