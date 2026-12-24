//! 从 `parse` 拆出：`parse_find`、`parse_command`、`parse_interact` 等。

use super::*;

/// 解析 `agent.find`。
pub fn parse_find(req: &Value) -> Result<FindReq, String> {
    let block = req
        .get("block")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or("参数 block 必须是非空字符串")?
        .to_string();
    let radius = req.get("radius").and_then(Value::as_i64).unwrap_or(32);
    if !(1..=i64::from(MAX_FIND_RADIUS)).contains(&radius) {
        return Err(format!("参数 radius 必须在 1..={MAX_FIND_RADIUS} 之间"));
    }
    Ok(FindReq {
        block,
        radius: radius as i32,
    })
}

/// 解析 `agent.command`。
pub fn parse_command(req: &Value) -> Result<String, String> {
    req.get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "参数 text 必须是非空字符串".into())
}

/// 解析 `agent.interact`。
pub fn parse_interact(req: &Value) -> Result<[Coord; 3], String> {
    let pos = req.get("pos").ok_or("参数 pos 缺失")?;
    as_cell(pos, "pos")
}

/// 解析 `agent.window_click`。
pub fn parse_window_click(req: &Value) -> Result<WindowClickReq, String> {
    let slot = req
        .get("slot")
        .and_then(Value::as_u64)
        .map(|n| u16::try_from(n).map_err(|_| "参数 slot 超出范围".to_string()))
        .transpose()?;
    let button = req.get("button").and_then(Value::as_u64).unwrap_or(0) as u8;
    let shift = req.get("shift").and_then(Value::as_bool).unwrap_or(false);
    Ok(WindowClickReq {
        slot,
        button,
        shift,
    })
}

/// 解析 `agent.events`。
pub fn parse_events(req: &Value) -> u64 {
    req.get("since").and_then(Value::as_u64).unwrap_or(0)
}
