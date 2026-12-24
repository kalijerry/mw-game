//! 面向玩家侧的代理工具 JSON Schema、参数示例与状态字段约定描述。

use super::{tool, tool_t};
use serde_json::{json, Value};

/// `agent.ego_state` 工具描述（含 `screen`、眼高/脚底坐标与可读天气名约定）。
pub(super) fn ego_state_tool(empty: Value) -> Value {
    tool(
        "agent.ego_state",
        "读取自我中心状态",
        "返回真实玩家可见的准星触达目标、光标锁定/可见、当前界面 screen（局内游玩规范值为 \"playing\"；非游玩/覆盖界面包括 \"title\"、\"loading\"、\"perf\"、\"paused\"、\"chat\"、\"map\"、\"inventory\" 等）、体征/饱食/氧气、手持物与光照/天气/时刻线索。天气同时返回内部标识 weather（如 \"base:clear\"）与可读名称 weather_name（如 \"晴朗\"）。坐标仅在调试面板或地图可见时（或 dev 模式）导出：pos 为脚底浮点坐标，block_pos 与 eye_block_pos 为眼高向下取整格坐标，feet_block_pos 为脚底向下取整格坐标，display_pos 为小地图/HUD 显示用的 round_ties_even 脚底整数坐标。sim_tick：单机为本地模拟毫秒/50，接服务端时为进局累计单调游玩毫秒/50。",
        empty,
        true,
    )
}

/// `agent.state` 工具描述（含 `screen`、眼高/脚底坐标与可读天气名约定）。
pub(super) fn state_tool(empty: Value) -> Value {
    tool(
        "agent.state",
        "读取当前状态",
        "返回当前界面 screen（局内游玩规范值为 \"playing\"）、模式、玩家位姿（pos 为脚底浮点坐标，eye_block_pos 为眼高向下取整格，feet_block_pos 为脚底向下取整格，display_pos 为 HUD/小地图 round_ties_even 脚底整数坐标）与生命/饥饿/氧气、手持物、准星目标、游戏时间（game_time_ms：单机为本地模拟毫秒，接服务端时为进局累计单调游玩毫秒）以及天气 weather 与可读名称 weather_name。",
        empty,
        true,
    )
}

/// `agent.hold` 工具描述（支持单动作 `action` 与并发组合 `actions`）。
pub(super) fn hold_tool() -> Value {
    tool_t(
        "agent.hold",
        "有界持续按键",
        "通过真实按键绑定按住单个动作（action）或并发组合动作（actions，例如 [\"forward\", \"jump\"]）有界毫秒数或 tick 数，严格受物理/碰撞/触达/冷却/体征约束。action 与 actions 二选一；支持 forward/w、back/s、left/a、right/d、jump、sneak/crouch、sprint、attack/primary、use/secondary、pick。",
        json!({
            "type": "object",
            "anyOf": [
                {"required": ["action"]},
                {"required": ["actions"]}
            ],
            "properties": {
                "action": {"type": "string", "description": "单个绑定动作名（与 actions 二选一）"},
                "actions": {
                    "type": "array",
                    "items": {"type": "string"},
                    "minItems": 1,
                    "maxItems": 8,
                    "uniqueItems": true,
                    "description": "并发按住的绑定动作名列表（与 action 二选一），例如 [\"forward\", \"jump\"]"
                },
                "duration_ms": {"type": "integer", "minimum": 1, "maximum": 10000, "description": "按住时长（毫秒，与 ticks 二选一）"},
                "ticks": {"type": "integer", "minimum": 1, "maximum": 200, "description": "按住 tick 数（20 Hz = 50ms/tick，与 duration_ms 二选一）"},
                "release": {"type": "boolean", "default": true, "description": "结束时是否自动松开按键"}
            },
            "examples": [
                {"action": "forward", "duration_ms": 500},
                {"actions": ["forward", "jump"], "ticks": 6, "release": true}
            ]
        }),
        false,
        15_000,
    )
}

/// `agent.widget_act` 工具描述（明确 `target_id` 与 `agent.ui` 返回字段 `id` 的映射与兼容别名）。
pub(super) fn widget_act_tool() -> Value {
    tool(
        "agent.widget_act",
        "交互语义界面控件",
        "按 agent.ui 返回的控件 id 走真实指针/焦点/滚轮路径交互，若控件禁用或被遮挡则拒绝。推荐传 target_id，也兼容直接传入 agent.ui 返回的 id 字段（两者同时传入且值不同会报错）。",
        json!({
            "type": "object",
            "anyOf": [
                {"required": ["target_id", "kind"]},
                {"required": ["id", "kind"]}
            ],
            "properties": {
                "target_id": {"type": "string", "description": "目标控件标识（对应 agent.ui 返回元素的 id 字段）"},
                "id": {"type": "string", "description": "target_id 的兼容别名（可直接透传 agent.ui 返回元素的 id）"},
                "kind": {
                    "type": "string",
                    "enum": ["click", "double_click", "right_click", "focus", "set_text", "toggle", "set_slider", "scroll", "key_press"],
                    "description": "语义交互动作类型"
                },
                "text": {"type": "string", "description": "set_text 的输入文本或 key_press 的按键名"},
                "value": {"type": "number", "description": "set_slider 的目标数值"},
                "scroll_delta": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "scroll 的滚动增量 [dx, dy]"}
            },
            "examples": [
                {"target_id": "btn_0", "kind": "click"},
                {"id": "btn_0", "kind": "click"},
                {"target_id": "input_0", "kind": "set_text", "text": "hello"}
            ]
        }),
        false,
    )
}

/// `agent.think_pause` 工具描述（明确规范 `screen` 值为 `"playing"`）。
pub(super) fn think_pause_tool() -> Value {
    tool(
        "agent.think_pause",
        "单机思考暂停",
        "仅在单机本地宿主游玩态（screen=\"playing\"，内部校验兼容旧值 \"play\"）暂停或恢复世界模拟（保持代理泵存活）；远端联机或性能模式硬拒绝。",
        json!({"type": "object", "properties": {"paused": {"type": "boolean"}}}),
        false,
    )
}

#[cfg(test)]
mod tests {
    use crate::agent::schema::tools_json;
    use serde_json::Value;

    #[test]
    fn player_tool_schemas_document_aliases_combos_and_conventions() {
        let arr = tools_json();
        let find = |name: &str| {
            arr.as_array()
                .unwrap()
                .iter()
                .find(|v| v.get("name").and_then(Value::as_str) == Some(name))
                .unwrap()
                .clone()
        };

        let widget = find("agent.widget_act");
        assert!(widget["inputSchema"]["properties"].get("id").is_some());
        assert!(widget["inputSchema"]["properties"]
            .get("target_id")
            .is_some());
        assert!(widget["inputSchema"]["properties"]["kind"]["enum"].is_array());
        assert!(widget["inputSchema"]["examples"].is_array());

        let hold = find("agent.hold");
        assert!(hold["inputSchema"]["properties"].get("action").is_some());
        assert!(hold["inputSchema"]["properties"].get("actions").is_some());
        assert!(hold["inputSchema"]["examples"].is_array());

        let ego = find("agent.ego_state");
        let ego_desc = ego["description"].as_str().unwrap();
        assert!(ego_desc.contains("\"playing\""));
        assert!(ego_desc.contains("eye_block_pos"));
        assert!(ego_desc.contains("feet_block_pos"));
        assert!(ego_desc.contains("display_pos"));
        assert!(ego_desc.contains("weather_name"));

        let state = find("agent.state");
        let state_desc = state["description"].as_str().unwrap();
        assert!(state_desc.contains("\"playing\""));
        assert!(state_desc.contains("weather_name"));
    }
}
