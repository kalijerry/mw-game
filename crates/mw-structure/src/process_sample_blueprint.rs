//! 工艺结构宿主契约（#6051）的最小样例蓝图：伸缩 3 至 7 层，带齐全部口位种类。
//!
//! 朝北基准布局（控制器在原点）：
//! - `[0, 0, 0]`：控制器 `base:process_sample_ctrl`
//! - `[0, 0, -1]`：物品入口 `base:port_item_in`（必需，编号 0）
//! - `[0, 0, 1]`：能量口 `base:port_energy_t1..t7`（必需，编号 0）
//! - `[0, -1, 0]`：外壳 `base:shell_t1..t7`（必需）
//! - `[-1, 0, 0]`：耗材口 `base:port_supply`（可选，编号 0）
//! - `[0, 1, 0]`：流体入口 `base:port_fluid_in_t1..t7`（可选，编号 0）
//! - `[-1, 1, 0]`：流体入口 `base:port_fluid_in_t1..t7`（可选，编号 1）
//! - `[-1, -1, 0]`：流体出口 `base:port_fluid_out_t1..t7`（可选，编号 0）
//! - 伸缩段沿 `+x` 重复 3 至 7 层，每层 1 格 `base:shell_t1..t7`，末端接 `base:port_item_out`（必需，编号 0）。

/// 样例蓝图编号。
pub const PROCESS_SAMPLE_ID: &str = "base:process_sample";
/// 样例控制器方块名。
pub const PROCESS_SAMPLE_CTRL: &str = "base:process_sample_ctrl";
/// 最小伸缩层数。
pub const SAMPLE_MIN_LAYERS: u32 = 3;
/// 最大伸缩层数。
pub const SAMPLE_MAX_LAYERS: u32 = 7;

fn tiered(prefix: &str) -> String {
    (1..=7)
        .map(|t| format!("\"{prefix}_t{t}\""))
        .collect::<Vec<_>>()
        .join(",")
}

/// 生成最小样例工艺结构蓝图 JSON。
pub fn process_sample_blueprint_json() -> String {
    let shells = tiered("base:shell");
    let power = tiered("base:port_energy");
    let fluid_in = tiered("base:port_fluid_in");
    let fluid_out = tiered("base:port_fluid_out");
    format!(
        r#"{{"id":"{PROCESS_SAMPLE_ID}","controllers":["{PROCESS_SAMPLE_CTRL}"],"cells":[
{{"at":[0,-1,0],"blocks":[{shells}]}},
{{"at":[0,0,-1],"blocks":["base:port_item_in"],"port":"item_in","index":0,"optional":false}},
{{"at":[0,0,1],"blocks":[{power}],"port":"power","index":0,"optional":false}},
{{"at":[-1,0,0],"blocks":["base:port_supply"],"port":"supply","index":0,"optional":true}},
{{"at":[0,1,0],"blocks":[{fluid_in}],"port":"fluid_in","index":0,"optional":true}},
{{"at":[-1,1,0],"blocks":[{fluid_in}],"port":"fluid_in","index":1,"optional":true}},
{{"at":[-1,-1,0],"blocks":[{fluid_out}],"port":"fluid_out","index":0,"optional":true}}
],"telescope":{{"step":[1,0,0],"min":{SAMPLE_MIN_LAYERS},"max":{SAMPLE_MAX_LAYERS},
"cells":[{{"at":[1,0,0],"blocks":[{shells}]}}],
"tail":[{{"at":[1,0,0],"blocks":["base:port_item_out"],"port":"item_out","index":0,"optional":false}}]}}}}"#
    )
}

/// 蓝图必需的方块名清单（用于宿主按方块表决定是否装载蓝图）。
pub fn process_sample_block_names() -> Vec<String> {
    let mut out = vec![
        PROCESS_SAMPLE_CTRL.to_owned(),
        "base:port_item_in".to_owned(),
        "base:port_item_out".to_owned(),
        "base:port_supply".to_owned(),
    ];
    for prefix in [
        "base:shell",
        "base:port_energy",
        "base:port_fluid_in",
        "base:port_fluid_out",
    ] {
        out.extend((1..=7).map(|t| format!("{prefix}_t{t}")));
    }
    out
}
