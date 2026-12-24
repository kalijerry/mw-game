//! 从 `schemas` 拆出：`tool_schemas_for`、`tool`。

use super::*;

/// 返回按运行模式过滤后的无头代理工具定义数组。
///
/// 在 [`AgentProfile::Authentic`] 模式下，会隐藏所有作弊、全知查询与直接状态旁路命令，
/// 并从 `agent.look` schema 中移除 `at` 绝对坐标瞄准参数。
pub fn tool_schemas_for(profile: AgentProfile) -> Value {
    let policy = tool_policy(profile);
    let all = tool_schemas();
    let Some(items) = all.as_array() else {
        return all;
    };
    let filtered: Vec<Value> = items
        .iter()
        .filter(|entry| {
            entry
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| is_command_allowed(&policy, name))
        })
        .cloned()
        .map(|mut entry| {
            if profile == AgentProfile::Authentic
                && entry.get("name").and_then(Value::as_str) == Some("agent.look")
            {
                entry["description"] =
                    json!("按偏航/俯仰角（弧度）调整视角（authentic 模式禁用 at 绝对坐标瞄准）。");
                if let Some(props) = entry
                    .pointer_mut("/inputSchema/properties")
                    .and_then(Value::as_object_mut)
                {
                    props.remove("at");
                }
            }
            entry
        })
        .collect();
    Value::Array(filtered)
}

pub(super) fn tool(name: &str, title: &str, desc: &str, schema: Value, read_only: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": schema,
        "readOnly": read_only,
    })
}
