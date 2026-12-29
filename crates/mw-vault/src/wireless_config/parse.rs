//! 无线配置 JSON 解析，供 `wireless_config` 的 `WirelessRules::parse` 复用。

use crate::wireless::BPS_SCALE;
use crate::wireless_config::{RelayTierSpec, TerminalTierSpec, WirelessRules};

fn u64_of(obj: &serde_json::Value, k: &str) -> Result<u64, String> {
    obj.get(k)
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| format!("无线配置缺少字段 {k}"))
}

fn u32_of(obj: &serde_json::Value, k: &str) -> Result<u32, String> {
    u32::try_from(u64_of(obj, k)?).map_err(|_| format!("字段 {k} 超出 u32 范围"))
}

fn bool_of(obj: &serde_json::Value, k: &str) -> Result<bool, String> {
    obj.get(k)
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| format!("无线配置缺少布尔字段 {k}"))
}

fn parse_terminal(root: &serde_json::Value, name: &str) -> Result<TerminalTierSpec, String> {
    let obj = root
        .get("terminal_tiers")
        .and_then(|t| t.get(name))
        .ok_or_else(|| format!("缺少终端档位 {name}"))?;
    let loss = u32_of(obj, "cross_dim_loss_bps")?;
    if loss >= BPS_SCALE {
        return Err(format!("终端档位 {name} 跨维损耗不能达到或超过 100%"));
    }
    Ok(TerminalTierSpec {
        allow_cross_dim: bool_of(obj, "allow_cross_dim")?,
        max_radius: i64::try_from(u64_of(obj, "max_radius")?)
            .map_err(|_| "字段 max_radius 超出 i64 范围".to_string())?,
        op_cost: u32_of(obj, "op_cost")?,
        cross_dim_loss_bps: loss,
    })
}

fn parse_relay(root: &serde_json::Value, name: &str) -> Result<RelayTierSpec, String> {
    let obj = root
        .get("relay_tiers")
        .and_then(|t| t.get(name))
        .ok_or_else(|| format!("缺少中继档位 {name}"))?;
    let loss = u32_of(obj, "cross_dim_loss_bps")?;
    if loss >= BPS_SCALE {
        return Err(format!("中继档位 {name} 跨维损耗不能达到或超过 100%"));
    }
    Ok(RelayTierSpec {
        allow_cross_dim: bool_of(obj, "allow_cross_dim")?,
        items_per_window: u64_of(obj, "items_per_window")?,
        fluid_ml_per_window: u64_of(obj, "fluid_ml_per_window")?,
        power_per_window: u64_of(obj, "power_per_window")?,
        standby_energy: u64_of(obj, "standby_energy")?,
        item_energy_cost: u64_of(obj, "item_energy_cost")?,
        fluid_energy_per_l: u64_of(obj, "fluid_energy_per_l")?,
        cross_dim_loss_bps: loss,
    })
}

impl WirelessRules {
    /// 解析无线配置 JSON。所有字段必填且损耗万分比须小于 `BPS_SCALE`。
    pub fn parse(text: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Ok(Self {
            terminal_battery_full: u32_of(&v, "terminal_battery_full")?,
            terminal_open_cost: u32_of(&v, "terminal_open_cost")?,
            local: parse_terminal(&v, "local")?,
            base: parse_terminal(&v, "base")?,
            cross_dim: parse_terminal(&v, "cross_dim")?,
            standard: parse_relay(&v, "standard")?,
            enhanced: parse_relay(&v, "enhanced")?,
            dimensional: parse_relay(&v, "dimensional")?,
        })
    }
}
