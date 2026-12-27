//! 代理世界与动作命令参数解析（纯函数，无显卡或窗口依赖）。

use mw_world::Coord;
use serde_json::Value;
mod parse_find_ops;
pub use parse_find_ops::parse_command;
pub use parse_find_ops::parse_events;
pub use parse_find_ops::parse_find;
pub use parse_find_ops::parse_interact;
pub use parse_find_ops::parse_window_click;

/// `blocks` 单次查询最大体积。
pub const MAX_BLOCKS_VOLUME: i64 = 4096;
/// `find` 最大搜索半径。
pub const MAX_FIND_RADIUS: i32 = 64;
/// `find` 最多返回的结果数。
pub const MAX_FIND_RESULTS: usize = 32;

/// 解析后的 `agent.look` 参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LookReq {
    /// 直接设置朝向（弧度）。
    Angles { yaw: f32, pitch: f32 },
    /// 瞄准世界坐标点（方块中心建议传入 +0.5）。
    At([f64; 3]),
}

/// 解析后的 `agent.act` 参数。
#[derive(Clone, Debug, PartialEq)]
pub struct ActReq {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
    pub attack: bool,
    pub use_item: bool,
    pub pick: bool,
    pub slot: Option<usize>,
    pub scroll: i32,
    pub seconds: f32,
}

/// 解析后的 `agent.blocks` 参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlocksReq {
    pub min: [Coord; 3],
    pub max: [Coord; 3],
}

/// 解析后的 `agent.find` 参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindReq {
    pub block: String,
    pub radius: i32,
}

/// 解析后的 `agent.window_click` 参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowClickReq {
    pub slot: Option<u16>,
    pub button: u8,
    pub shift: bool,
}

fn as_cell(v: &Value, name: &str) -> Result<[Coord; 3], String> {
    let arr = v
        .as_array()
        .ok_or_else(|| format!("参数 {name} 必须是长度为 3 的整数数组"))?;
    if arr.len() != 3 {
        return Err(format!("参数 {name} 必须是长度为 3 的整数数组"));
    }
    let mut out = [0; 3];
    for (i, item) in arr.iter().enumerate() {
        out[i] = item
            .as_i64()
            .and_then(|n| Coord::try_from(n).ok())
            .ok_or_else(|| format!("参数 {name}[{i}] 必须是整数"))?;
    }
    Ok(out)
}

fn as_f64_3(v: &Value, name: &str) -> Result<[f64; 3], String> {
    let arr = v
        .as_array()
        .ok_or_else(|| format!("参数 {name} 必须是长度为 3 的数值数组"))?;
    if arr.len() != 3 {
        return Err(format!("参数 {name} 必须是长度为 3 的数值数组"));
    }
    let mut out = [0f64; 3];
    for (i, item) in arr.iter().enumerate() {
        out[i] = item
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("参数 {name}[{i}] 必须是有限数值"))?;
    }
    Ok(out)
}

fn req_seconds(req: &Value, default: f32) -> Result<f32, String> {
    let s = req
        .get("seconds")
        .map(|v| {
            v.as_f64()
                .map(|n| n as f32)
                .ok_or_else(|| "参数 seconds 必须是数值".to_string())
        })
        .transpose()?
        .unwrap_or(default);
    if !s.is_finite() || !(0.0..=60.0).contains(&s) {
        return Err("参数 seconds 必须在 0 到 60 之间".into());
    }
    Ok(s)
}

/// 解析 `agent.look`。
pub fn parse_look(req: &Value) -> Result<LookReq, String> {
    if let Some(at) = req.get("at") {
        return Ok(LookReq::At(as_f64_3(at, "at")?));
    }
    let yaw = req
        .get("yaw")
        .and_then(Value::as_f64)
        .ok_or_else(|| "需要提供 at:[x,y,z] 或 yaw/pitch".to_string())? as f32;
    let pitch = req
        .get("pitch")
        .and_then(Value::as_f64)
        .ok_or_else(|| "需要提供 at:[x,y,z] 或 yaw/pitch".to_string())? as f32;
    if !yaw.is_finite() || !pitch.is_finite() {
        return Err("yaw 和 pitch 必须是有限数值".into());
    }
    Ok(LookReq::Angles { yaw, pitch })
}

/// 解析 `agent.act`。
pub fn parse_act(req: &Value) -> Result<ActReq, String> {
    let flag = |k: &str| req.get(k).and_then(Value::as_bool).unwrap_or(false);
    let slot = match req.get("slot") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| "参数 slot 必须是 0..8 的整数".to_string())?;
            if n > 8 {
                return Err("参数 slot 必须在 0..8 之间".into());
            }
            Some(n as usize)
        }
    };
    let scroll = req
        .get("scroll")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(-99, 99) as i32;
    Ok(ActReq {
        forward: flag("forward"),
        back: flag("back"),
        left: flag("left"),
        right: flag("right"),
        jump: flag("jump"),
        sneak: flag("sneak"),
        sprint: flag("sprint"),
        attack: flag("attack"),
        use_item: flag("use"),
        pick: flag("pick"),
        slot,
        scroll,
        seconds: req_seconds(req, 0.25)?,
    })
}

/// 解析 `agent.wait`。
pub fn parse_wait(req: &Value) -> Result<f32, String> {
    req_seconds(req, 0.5)
}

/// 解析 `agent.blocks`。
pub fn parse_blocks(req: &Value) -> Result<BlocksReq, String> {
    let cell = |name: &str| {
        req.get(name)
            .and_then(|v| as_cell(v, name).ok())
            .ok_or_else(|| format!("{name} 必须是 3 个整数 [x,y,z]"))
    };
    let (min, max) = if req.get("center").is_some() {
        if req.get("min").is_some() || req.get("max").is_some() {
            return Err("min/max 和 center/radius 不能混用".into());
        }
        let c = cell("center")?;
        let r = match req.get("radius") {
            None => 4,
            Some(v) => v.as_i64().ok_or("radius 必须是整数")?,
        };
        // 两端都包含，15³ <= 4096 < 17³。
        if !(0..=7).contains(&r) {
            return Err("radius 必须在 0..=7 范围内".into());
        }
        let mut min = c;
        let mut max = c;
        for i in 0..3 {
            min[i] = c[i].checked_sub(r).ok_or("查询范围超出坐标边界")?;
            max[i] = c[i].checked_add(r).ok_or("查询范围超出坐标边界")?;
        }
        (min, max)
    } else if req.get("radius").is_some() {
        return Err("radius 需要提供 center".into());
    } else {
        (cell("min")?, cell("max")?)
    };
    let mut volume = 1u64;
    for i in 0..3 {
        if min[i] > max[i] {
            return Err("min 不能大于 max".into());
        }
        volume = volume.saturating_mul(max[i].abs_diff(min[i]).saturating_add(1));
    }
    if volume > MAX_BLOCKS_VOLUME as u64 {
        return Err(format!("查询体积超过上限 {MAX_BLOCKS_VOLUME}"));
    }
    Ok(BlocksReq { min, max })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod block_tests;
