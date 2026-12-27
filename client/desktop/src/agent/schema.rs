//! 代理命令工具清单与 JSON Schema 描述。

mod player;

use serde_json::{json, Value};

pub(super) fn tool(
    name: &str,
    title: &str,
    description: &str,
    schema: Value,
    read_only: bool,
) -> Value {
    json!({"name": name, "title": title, "description": description, "inputSchema": schema, "readOnly": read_only})
}

pub(super) fn tool_t(
    name: &str,
    title: &str,
    description: &str,
    schema: Value,
    read_only: bool,
    timeout_ms: u64,
) -> Value {
    json!({"name": name, "title": title, "description": description, "inputSchema": schema, "readOnly": read_only, "timeout_ms": timeout_ms})
}

/// 返回桌面端支持的全部代理命令清单（兼容 `dev` 模式）。
#[cfg(test)]
pub fn tools_json() -> Value {
    tools_json_for(super::profile::AgentProfile::Dev)
}

/// 按运行模式返回桌面端可见的代理命令清单（`authentic` 模式下隐藏作弊与全知工具）。
pub fn tools_json_for(profile: super::profile::AgentProfile) -> Value {
    let empty = json!({"type": "object", "properties": {}});
    let all = vec![
        player::ego_state_tool(empty.clone()),
        tool_t(
            "agent.look_delta",
            "平滑限速旋转视角",
            "按人类角速度上限分帧平滑应用水平/俯仰角增量（度）。",
            json!({"type": "object", "properties": {"dyaw_deg": {"type": "number"}, "dpitch_deg": {"type": "number"}, "max_speed_deg_per_sec": {"type": "number"}, "duration_ms": {"type": "integer", "minimum": 0, "maximum": 5000}}}),
            false,
            10_000,
        ),
        player::hold_tool(),
        player::widget_act_tool(),
        tool_t(
            "agent.drag",
            "有界拖拽操作",
            "按起点/终点控件 id 或有界逻辑坐标执行平滑拖拽路径。",
            json!({"type": "object", "required": ["from_id", "to_id"], "properties": {"from_id": {"type": "string"}, "to_id": {"type": "string"}, "from_pos": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}, "to_pos": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}, "duration_ms": {"type": "integer", "minimum": 0, "maximum": 5000}, "button": {"type": "string", "enum": ["primary", "secondary", "middle"]}}}),
            false,
            10_000,
        ),
        player::think_pause_tool(),
        player::state_tool(empty.clone()),
        tool("agent.inventory", "读取背包", "返回当前快捷栏选中下标与全部非空背包槽位。", empty.clone(), true),
        tool(
            "agent.look",
            "调整视角",
            "按 yaw/pitch（弧度）或世界坐标 at:[x,y,z] 设置玩家朝向。",
            json!({"type": "object", "properties": {"yaw": {"type": "number"}, "pitch": {"type": "number"}, "at": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}}}),
            false,
        ),
        tool_t(
            "agent.act",
            "持续执行逻辑输入",
            "通过真实按键绑定路径按住移动、跳跃、潜行、疾跑、攻击或使用，持续 seconds 实时秒后松开，返回动作后状态摘要与期间事件。",
            json!({"type": "object", "properties": {"forward": {"type": "boolean"}, "back": {"type": "boolean"}, "left": {"type": "boolean"}, "right": {"type": "boolean"}, "jump": {"type": "boolean"}, "sneak": {"type": "boolean"}, "sprint": {"type": "boolean"}, "attack": {"type": "boolean"}, "use": {"type": "boolean"}, "pick": {"type": "boolean"}, "slot": {"type": "integer", "minimum": 0, "maximum": 8}, "scroll": {"type": "integer"}, "seconds": {"type": "number", "minimum": 0, "maximum": 60}}}),
            false,
            65_000,
        ),
        tool_t(
            "agent.wait",
            "等待时间推进",
            "不施加输入，按实时秒数推进主循环与游戏时间。",
            json!({"type": "object", "properties": {"seconds": {"type": "number", "minimum": 0, "maximum": 60}}}),
            false,
            65_000,
        ),
        tool(
            "agent.blocks",
            "查询区域非空气方块",
            "查询已载入的非空气方块。任选 min/max 或 center 加可选整数半径（0 到 7，默认 4）。含两端，最多 4096 格。",
            json!({
                "type": "object",
                "oneOf": [
                    {"required": ["min", "max"], "not": {"anyOf": [{"required": ["center"]}, {"required": ["radius"]}]}},
                    {"required": ["center"], "not": {"anyOf": [{"required": ["min"]}, {"required": ["max"]}]}}
                ],
                "properties": {
                    "min": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "max": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "center": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "radius": {"type": "integer", "minimum": 0, "maximum": 7, "default": 4}
                }
            }),
            true,
        ),
        tool(
            "agent.find",
            "查找附近方块",
            "按方块标识（如 base:stone）在半径 <=64 内查找最近的最多 32 个已载入位置。",
            json!({"type": "object", "required": ["block"], "properties": {"block": {"type": "string"}, "radius": {"type": "integer", "minimum": 1, "maximum": 64}}}),
            true,
        ),
        tool(
            "agent.command",
            "执行聊天命令",
            "提交聊天或斜杠命令（联机或本地服务模式下等待服务端回执，带超时），返回本次新增的聊天输出行。",
            json!({"type": "object", "required": ["text"], "properties": {"text": {"type": "string"}}}),
            false,
        ),
        tool(
            "agent.action",
            "提交结构化玩家操作",
            "经 VoxelGame::queue_action 提交 Action（break/use_block/pickup/inv/container/palette/craft/throw），下一模拟步完成后返回 ActionResult。",
            json!({"type": "object", "required": ["type"], "properties": {"type": {"type": "string", "enum": ["break","use_block","pickup","inv","container","palette","craft","throw"]}, "pos": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}, "face": {"type": "integer"}, "hand": {"type": "integer"}, "look": {"type": "integer"}, "drop_id": {"type": "integer"}, "kind": {"type": "integer"}, "slot": {"type": "integer"}, "slot2": {"type": "integer"}, "button": {"type": "integer"}, "count": {"type": "integer"}, "item": {"type": "integer"}, "dim": {"type": "integer"}, "mode": {"type": "integer"}, "from": {"type": "integer"}, "aim": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2}}}),
            false,
        ),
        tool(
            "agent.interact",
            "右键交互方块",
            "瞄准指定方块中心并经真实使用输入路径触发一次右键（可用于开箱子或机器窗口）。",
            json!({"type": "object", "required": ["pos"], "properties": {"pos": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}}}),
            false,
        ),
        tool("agent.window", "读取当前窗口", "返回当前打开窗口的标识、提示信息与限制说明。", empty.clone(), true),
        tool(
            "agent.window_click",
            "点击当前窗口槽位",
            "经 Action::Inv 提交背包/窗口槽位点击操作。",
            json!({"type": "object", "properties": {"slot": {"type": "integer", "minimum": 0}, "button": {"type": "integer", "minimum": 0}, "shift": {"type": "boolean"}}}),
            false,
        ),
        tool(
            "agent.events",
            "读取增量事件",
            "返回 seq >= since 的聊天、提示、动作结果、死亡与存档提示事件（t_ms：标题为 0，加载页为加载耗时，单机为本地模拟毫秒，接服务端时为进局累计单调游玩毫秒）。",
            json!({"type": "object", "properties": {"since": {"type": "integer", "minimum": 0}}}),
            true,
        ),
        tool("agent.save", "保存游戏", "立刻保存当前单人世界、背包和叠加状态。", empty.clone(), false),
        tool("agent.quit", "保存并退出", "存档（如果在局内）并退出桌面进程。", empty.clone(), false),
        tool(
            "agent.key",
            "注入键盘事件",
            "经真实窗口/绑定与 egui 事件路径注入按键（press/down/up），标题、暂停、背包和游玩都可用。",
            json!({"type": "object", "required": ["key"], "properties": {"key": {"type": "string"}, "action": {"type": "string", "enum": ["press", "down", "up"]}}}),
            false,
        ),
        tool(
            "agent.mouse",
            "注入鼠标事件",
            "以窗口逻辑像素坐标（与 agent.ui rect 相同坐标系）注入移动、点击、按下、松开或滚轮。",
            json!({"type": "object", "required": ["x", "y"], "properties": {"x": {"type": "number"}, "y": {"type": "number"}, "button": {"type": "string", "enum": ["left", "right", "middle", "back", "forward"]}, "action": {"type": "string", "enum": ["move", "click", "down", "up"]}, "scroll": {"type": "number"}}}),
            false,
        ),
        tool(
            "agent.text",
            "输入文本",
            "向当前焦点输入框或聊天框注入文本（走 egui Text 与输入法提交路径）。",
            json!({"type": "object", "required": ["text"], "properties": {"text": {"type": "string"}}}),
            false,
        ),
        tool_t(
            "agent.screenshot",
            "抓取当前画面截图",
            "把当前渲染帧（含界面）保存为 PNG 并返回路径与宽高；默认写到探针目录。",
            json!({"type": "object", "properties": {"path": {"type": "string"}}}),
            true,
            30_000,
        ),
        tool("agent.ui", "列出可见界面元素", "扫描 mw-ui 绘制列表输出按钮与物品格标签及逻辑像素矩形；直接用 egui 绘制的叠加面板（如聊天、锁/控制器弹窗）暂不在列表内。", empty.clone(), true),
        tool("agent.actors", "列出生物与残影", "列出半径内的活跃生物（含受击变红强度）与死亡倒地下沉残影。", json!({"type": "object", "properties": {"radius": {"type": "number", "minimum": 0.5, "maximum": 128}, "kind": {"type": "string"}}}), true),
        tool("agent.drops", "列出地面掉落物", "列出半径内的地面掉落物（物品键、数量、坐标、距离）。", json!({"type": "object", "properties": {"radius": {"type": "number", "minimum": 0.5, "maximum": 128}}}), true),
        tool("agent.spawn_actor", "生成生物", "在单机世界指定位置或玩家前方生成一只指定种类的生物。", json!({"type": "object", "required": ["kind"], "properties": {"kind": {"type": "string"}, "pos": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}, "ahead": {"type": "number", "minimum": 0.5, "maximum": 32}, "residency": {"type": "string", "enum": ["persistent", "ephemeral"]}}}), false),
        tool("agent.set_blocks", "批量放置方块", "一次批量写入最多 512 格方块（支持 blocks 列表或 min/max/block 填充），便于快速搭建水池、熔岩坑或测试场地。", json!({"type": "object", "properties": {"min": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}, "max": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}, "block": {"type": "string"}, "blocks": {"type": "array", "items": {"type": "object"}}}}), false),
        tool("agent.trials", "列出试玩场景", "列出全部内置功能试玩场景及分类、模式与初始物品。", empty, true),
        tool_t(
            "agent.frames",
            "等待渲染帧",
            "等待 n 个渲染帧完成后返回。",
            json!({"type": "object", "properties": {"n": {"type": "integer", "minimum": 1, "maximum": 600}}}),
            false,
            60_000,
        ),
    ];
    Value::Array(
        all.into_iter()
            .filter(|item| {
                item.get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|n| super::profile::is_tool_visible(profile, n))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_all_required_desktop_tools() {
        let arr = tools_json();
        let names: Vec<_> = arr
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.get("name").and_then(Value::as_str))
            .collect();
        for required in [
            "agent.state",
            "agent.inventory",
            "agent.look",
            "agent.act",
            "agent.wait",
            "agent.blocks",
            "agent.find",
            "agent.command",
            "agent.action",
            "agent.interact",
            "agent.window",
            "agent.window_click",
            "agent.events",
            "agent.save",
            "agent.quit",
            "agent.key",
            "agent.mouse",
            "agent.text",
            "agent.screenshot",
            "agent.ui",
            "agent.frames",
            "agent.actors",
            "agent.drops",
            "agent.spawn_actor",
            "agent.set_blocks",
            "agent.trials",
        ] {
            assert!(names.contains(&required), "缺少工具 {required}");
        }
    }

    #[test]
    fn authentic_tools_hide_cheat_and_omniscient_commands() {
        let arr = tools_json_for(super::super::profile::AgentProfile::Authentic);
        let names: Vec<_> = arr
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.get("name").and_then(Value::as_str))
            .collect();
        for forbidden in super::super::profile::AUTHENTIC_FORBIDDEN {
            assert!(!names.contains(forbidden), "authentic 不应暴露 {forbidden}");
        }
        for required in [
            "agent.ego_state",
            "agent.look_delta",
            "agent.hold",
            "agent.widget_act",
            "agent.drag",
            "agent.think_pause",
        ] {
            assert!(names.contains(&required), "authentic 应暴露 {required}");
        }
    }

    #[test]
    fn clock_tool_descriptions_document_remote_semantics() {
        let arr = tools_json();
        let desc = |name: &str| {
            arr.as_array()
                .unwrap()
                .iter()
                .find(|v| v.get("name").and_then(Value::as_str) == Some(name))
                .and_then(|v| v.get("description").and_then(Value::as_str))
                .unwrap()
        };
        assert!(desc("agent.state").contains("接服务端时为进局累计单调游玩毫秒"));
        assert!(desc("agent.ego_state").contains("接服务端时为进局累计单调游玩毫秒/50"));
        assert!(desc("agent.events").contains("接服务端时为进局累计单调游玩毫秒"));
    }
}
