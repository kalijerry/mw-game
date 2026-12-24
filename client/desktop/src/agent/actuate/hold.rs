//! 有界持续输入（`agent.hold`）参数解析与校验：兼容单动作 `action` 与组合动作 `actions`。

#[cfg(test)]
use mw_playtest::HoldInput;
use mw_ui::Action as UiBind;
use serde_json::Value;

/// 单次 `agent.hold` 最大持续时长（毫秒）。
pub const MAX_HOLD_MS: u32 = 10_000;
/// 单次 `agent.hold` 最大持续 tick 数（20 Hz = 50ms/tick）。
pub const MAX_HOLD_TICKS: u32 = 200;
/// 单次 `agent.hold` 最多同时按住的动作数。
pub const MAX_HOLD_ACTIONS: usize = 8;

/// 支持的 `agent.hold` 绑定动作名清单（含常见别名）。
#[cfg(test)]
pub const SUPPORTED_HOLD_ACTIONS: &[&str] = &[
    "forward",
    "w",
    "back",
    "s",
    "left",
    "a",
    "right",
    "d",
    "jump",
    "sneak",
    "crouch",
    "sprint",
    "attack",
    "primary",
    "use",
    "secondary",
    "pick",
];

/// 解析后的 `agent.hold` 并发按住计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoldPlan {
    /// 去重后保留顺序的动作名称列表（至少 1 项）。
    pub actions: Vec<String>,
    /// 与 `actions` 一一对应的按键绑定列表。
    pub binds: Vec<UiBind>,
    /// 按住时长（毫秒）。
    pub duration_ms: u32,
    /// 结束后是否释放按键（默认 `true`）。
    pub release: bool,
}

/// 把单个动作名映射为 `(规范化小写名, UiBind)`。
pub fn parse_hold_bind(raw: &str) -> Result<(String, UiBind), String> {
    let action = raw.trim().to_ascii_lowercase();
    if action.is_empty() {
        return Err("hold 动作名不能为空".into());
    }
    let bind = match action.as_str() {
        "forward" | "w" => UiBind::Forward,
        "back" | "s" => UiBind::Back,
        "left" | "a" => UiBind::Left,
        "right" | "d" => UiBind::Right,
        "jump" => UiBind::Jump,
        "sneak" | "crouch" => UiBind::Sneak,
        "sprint" => UiBind::Sprint,
        "attack" | "primary" => UiBind::Attack,
        "use" | "secondary" => UiBind::Use,
        "pick" => UiBind::PickBlock,
        other => {
            return Err(format!(
                "不支持的 hold 动作：{other}（支持：forward/w、back/s、left/a、right/d、jump、sneak/crouch、sprint、attack/primary、use/secondary、pick）"
            ));
        }
    };
    Ok((action, bind))
}

/// 将动作列表格式化为兼容旧 `action` 字段的字符串（单项如 `"forward"`，多项如 `"forward+jump"`）。
pub fn format_hold_action(actions: &[String]) -> String {
    actions.join("+")
}

fn parse_duration_ms(req: &Value) -> Result<u32, String> {
    if let Some(ticks) = req.get("ticks").and_then(Value::as_u64) {
        if ticks == 0 || ticks > u64::from(MAX_HOLD_TICKS) {
            return Err(format!("ticks 必须在 1..={MAX_HOLD_TICKS} 之间"));
        }
        return Ok((ticks * 50) as u32);
    }
    let ms = req
        .get("duration_ms")
        .and_then(Value::as_u64)
        .ok_or("需要提供 duration_ms 或 ticks")?;
    if ms == 0 || ms > u64::from(MAX_HOLD_MS) {
        return Err(format!("duration_ms 必须在 1..={MAX_HOLD_MS} 之间"));
    }
    Ok(ms as u32)
}

/// 解析并校验 `agent.hold` 请求：支持单动作 `action` 或并发组合 `actions`。
pub fn parse_hold_plan(req: &Value) -> Result<HoldPlan, String> {
    let single = req.get("action").filter(|v| !v.is_null());
    let multi = req.get("actions").filter(|v| !v.is_null());
    if single.is_some() && multi.is_some() {
        return Err("不能同时传入 action 与 actions，请只传其一".into());
    }

    let raw_list: Vec<&str> = if let Some(arr_val) = multi {
        let arr = arr_val
            .as_array()
            .ok_or("actions 必须是非空动作字符串数组")?;
        if arr.is_empty() {
            return Err("actions 不能为空数组".into());
        }
        if arr.len() > MAX_HOLD_ACTIONS {
            return Err(format!("actions 数量不能超过 {MAX_HOLD_ACTIONS}"));
        }
        let mut out = Vec::with_capacity(arr.len());
        for (i, item) in arr.iter().enumerate() {
            let s = item
                .as_str()
                .ok_or_else(|| format!("actions[{i}] 必须是字符串"))?;
            out.push(s);
        }
        out
    } else if let Some(act_val) = single {
        let s = act_val
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("缺少 action 字符串参数")?;
        vec![s]
    } else {
        return Err("缺少 action 字符串或 actions 数组参数".into());
    };

    let mut actions = Vec::with_capacity(raw_list.len());
    let mut binds = Vec::with_capacity(raw_list.len());
    for raw in raw_list {
        let (name, bind) = parse_hold_bind(raw)?;
        if !binds.contains(&bind) {
            actions.push(name);
            binds.push(bind);
        }
    }
    let duration_ms = parse_duration_ms(req)?;
    let release = req.get("release").and_then(Value::as_bool).unwrap_or(true);
    Ok(HoldPlan {
        actions,
        binds,
        duration_ms,
        release,
    })
}

/// 兼容单动作解析入口（若传入多个组合动作则返回错误，请改用 [`parse_hold_plan`]）。
#[cfg(test)]
pub fn parse_hold(req: &Value) -> Result<(HoldInput, UiBind), String> {
    let plan = parse_hold_plan(req)?;
    if plan.actions.len() != 1 {
        return Err("parse_hold 仅支持单动作，组合动作请使用 parse_hold_plan".into());
    }
    Ok((
        HoldInput {
            action: plan.actions[0].clone(),
            duration_ms: plan.duration_ms,
            release: plan.release,
        },
        plan.binds[0],
    ))
}
