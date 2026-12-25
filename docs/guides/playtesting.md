# 真实玩家 AI 试玩手册

本手册说明如何以受限的**真实玩家视角**运行 AI 试玩、如何用**旁路预言机**捕获卡死/黑屏/异常日志并导出脱敏证据包，以及当前已验证与待实测的平台矩阵。总览见总单 `#3638`。

## 与其他试玩和调试指南的分工

| 指南 | 核心目标 | 视角与权限 | 默认角色/入口 |
| --- | --- | --- | --- |
| 本手册（真实玩家试玩） | 模拟真实玩家体验、发现界面/引导/手感/软锁/视觉/音频问题并生成脱敏草稿 | `authentic` 受限视角，禁用作弊与全知查询；旁路预言机只读隔离 | `mw-game --playtest`、`mw-agent --playtest-profile authentic`、`mw-mcp --mcp-role=player\|oracle` |
| [开发者工具](devtools.md)（`#2454`） | 开发期性能分析、卡顿录制、中间画面检查与整局功能测试 | `dev` 角色，允许 `agent.command` 等调试命令 | `--probe` / `--agent`、`mw-mcp`（默认 `dev`） |
| [自动代玩](autoplay.md)（`#2289`） | 无人值守按配方推进生存里程碑，扫出配方或流程断点 | 内部脚本化键鼠与窗口按钮驱动 | `mw-autoplay` |
| [试玩自查](self-audit.md) | 发版前固定场景与交互截图回归，有失败项即非零退出 | 固定场景脚本 + 真实渲染截图 | `mw-game --audit <输出目录>` |

## 架构概览

真实玩家试玩采用**双路角色隔离**与**三前缀扩展组合**（由 `client/desktop/src/probe_ext.rs` 经 `CompositeExtension` 挂载）：

- `agent.*`：玩家操作与自我中心状态查询。桌面 `--playtest` 默认锁定 `authentic`，禁用作弊与瞬时瞄准；纯 `--agent` / `MW_AGENT=1` 维持 `dev` 以兼容既有工具流。
- `audio.*`：`audio.cues` 归 `player` 可见（仅暴露相对方位、距离分档、音效键、音量与静音/遮挡/丢弃标记，不含精确世界坐标）；`audio.anomalies` 仅归 `oracle` 可见（持续静音、丢弃激增、缺键、重复削波）。
- `oracle.*`：旁路只读预言机（`oracle.status`、`oracle.events`、`oracle.replay`、`oracle.shots`、`oracle.bundle`），零游戏操作命令，仅对 `oracle` / `dev` 角色开放。
- `endpoint.json`：探针发现文件在启用代理控制时写入 `"control": true` 与 `"profile": "authentic" | "dev"`；`mw-mcp --mcp-role=player` 若发现目标不是 `"authentic"`，会隐藏全部动态工具并拒绝转发任何动态调用。

## 运行步骤

### 1. 校验任务剧本与玩家画像

内置任务剧本在 `tools/playtest/missions/`（7 份：`01_onboarding` 至 `07_base_mainline_victory`），玩家画像在 `tools/playtest/personas/`（4 份：`novice`、`builder`、`explorer`、`a11y_focused`）。

```bash
python3 -B tools/playtest/runner.py \
  --mission tools/playtest/missions/01_onboarding.json \
  --persona tools/playtest/personas/novice.json \
  --validate-only
```

### 2. 无头 `authentic` 试玩与确定性回放

无头宿主 `mw-agent` 默认保持 `dev` 以兼容 `#2454`；真实玩家试玩**必须**显式传 `--playtest-profile authentic`：

```bash
# 探针常驻模式（供 mw-mcp 连接）
MW_PROBE_DIR=/tmp/mw-playtest-probe \
  mw-agent --playtest-profile authentic --flat --seed 11 --port 0

# 脚本回放与确定性 JSONL 旁路录制
mw-agent --playtest-profile authentic --flat --seed 17 \
  --replay-out /tmp/run1.jsonl --script /tmp/loop.jsonl
# 纯底座（零玩法包）四幕主线试玩
MW_PROBE_DIR=/tmp/mw-playtest-base \
  mw-agent --playtest-profile authentic --packs sandbox --seed 2026 --port 0
```

无头 `authentic` 模式下本地权威宿主强制 `cheats=false`，且拒绝 `--creative` 与 `agent.world(creative=true)`。`agent.state` 额外暴露来自权威 `MWM2` 快照的只读 `mainline_hud` 字段（不含任何未探索坐标或内部实体 ID）。

### 3. 桌面双后端运行（`wgpu` / `metal`）

桌面客户端支持 `--backend=wgpu`（默认跨平台后端）与 `--backend=metal`（仅 macOS 原生并行 Metal 后端）：

```bash
# 默认 wgpu 后端 + authentic 试玩模式
MW_PROBE_DIR=/tmp/mw-probe-wgpu MW_PROBE_PORT=0 \
  mw-game --playtest --playtest-profile=authentic --backend=wgpu

# macOS 原生 Metal 后端（离屏回读已实现 readback_rgba 与 write_png，见 client/metal/src/surface/readback.rs）
MW_PROBE_DIR=/tmp/mw-probe-metal MW_PROBE_PORT=0 \
  mw-game --playtest --playtest-profile=authentic --backend=metal
```

> 说明：桌面端 `metal_backend.rs` 目前对 `--backend=metal` 分派离屏冒烟、截图或交互预览；`tools/playtest/runner.py` 中的 `build_game_command` 会生成 `--clock-mode` 与 `--probe-port` 参数，当前桌面入口通过 `MW_PROBE_PORT` 与 `MW_PROBE_DIR` 环境变量配置探针监听端口与发现目录，后续接入完整命令行参数透传前请以环境变量方式运行。

### 4. 双人联机与独立服务端

联机与性能敏感任务**强制使用 `realtime` 时钟**，拒绝 `think-pause`：

```bash
# 方式一：由 dev 角色 mw-mcp 的 mw_launch 启动独立服务端（target="server"）
# 方式二：直接启动 mw-network
mw-network host <世界目录> --listen 127.0.0.1:25565 --portmap off --stop-file /tmp/stop
```

然后分别为两名玩家客户端以独立的 `MW_PROBE_DIR` 启动 `--playtest --playtest-profile=authentic`，并通过各自隔离的 `mw-mcp --mcp-role=player` 连接。

### 5. 双角色连接 `mw-mcp`

```bash
# 玩家视角桥接（静态仅暴露 mw_batch，动态仅在 profile="authentic" 时暴露白名单）
MW_PROBE_DIR=/tmp/mw-playtest-probe mw-mcp --mcp-role=player --max-shot-edge=1280

# 预言机只读桥接（遥测 + oracle.* + audio.anomalies + mw_evidence + mw_report_export）
MW_PROBE_DIR=/tmp/mw-playtest-probe mw-mcp --mcp-role=oracle
```

`resources/list` 同样按角色隔离：`player` 仅可见 `mw://playtest/missions`；`oracle` 与 `dev` 额外可见 `mw://playtest/shots/manifest`。

## 玩家侧 MCP 工具参数与状态字段约定

以下约定同时适用于桌面端 `agent.*` 工具与经 `mw-mcp` 透传的 `mw_agent_*` 工具，并保持既有调用向后兼容：

### 1. `mw_agent_ui` 与 `mw_agent_widget_act` 控件标识

`mw_agent_ui` 返回元素的标识键为 `id`。`mw_agent_widget_act` 推荐使用 `target_id`，同时兼容直接传入 `id`（两者若同时传入且值不同会返回错误）：

```json
{"target_id": "btn_0", "kind": "click"}
{"id": "btn_0", "kind": "click"}
{"target_id": "input_0", "kind": "set_text", "text": "hello"}
```

`kind` 支持：`click`、`double_click`、`right_click`、`focus`、`set_text`、`toggle`、`set_slider`、`scroll`、`key_press`。

### 2. `mw_agent_hold` 单动作与并发组合动作

`action`（单个动作字符串）与 `actions`（去重后的动作数组，1..=8 项）二选一；时长支持 `duration_ms`（1..=10000）或 `ticks`（1..=200，20 Hz = 50ms/tick）：

```json
{"action": "forward", "duration_ms": 500}
{"actions": ["forward", "jump"], "ticks": 6, "release": true}
```

支持动作名：`forward`/`w`、`back`/`s`、`left`/`a`、`right`/`d`、`jump`、`sneak`/`crouch`、`sprint`、`attack`/`primary`、`use`/`secondary`、`pick`。返回值保留 `action`（组合时形如 `"forward+jump"`）并补充 `actions` 数组。

### 3. `screen` 枚举值约定

- 局内游玩规范值为 `"playing"`（与 `agent.state`、`agent.ego_state`、`agent.window`、`agent.ui` 一致）。
- 非游玩与覆盖界面包括：`"title"`、`"loading"`、`"perf"`、`"paused"`、`"chat"`、`"map"`、`"inventory"`、`"creative"`、`"machine"`、`"recipes"` 等。
- `agent.think_pause` 的内部目标校验以 `"playing"` 为规范值，并继续兼容旧值 `"play"`。

### 4. 坐标与天气字段约定

- 坐标字段区分（`authentic` 模式下仅在调试面板或地图可见时返回）：
  - `player.pos`：玩家**脚底**浮点世界坐标 `[x, y, z]`。
  - `player.block_pos` / `player.eye_block_pos`：**眼高**向下取整的方块格坐标（`block_pos` 保持既有眼高语义以兼容旧调用）。
  - `player.feet_block_pos`：**脚底**向下取整的方块格坐标。
  - `player.display_pos`：与游戏内小地图/HUD 一致的脚底整数显示坐标（`round_ties_even`）。
- 天气字段：保留内部标识 `weather`（如 `"base:clear"`、`"base:rain"`、`"base:thunder"`），新增可读名称 `weather_name`（如 `"晴朗"`、`"降雨"`、`"雷暴"`；自定义天气去除命名空间并将 `_` 转为空格）。非游玩界面返回空字符串 `""`。

## 双时钟与令牌预算策略

### 时钟模式

| 模式 | 适用场景 | 行为与约束 |
| --- | --- | --- |
| `think-pause`（剧本值 `think_pause`） | 仅单机、非性能敏感任务（如 `01_onboarding`） | 模型推理间隙暂停世界推进；`mw_launch` 与 `tools/playtest/runner.py` 在联机、独立服务端或性能敏感任务上硬性拒绝 |
| `realtime` | 联机、战斗/载具、性能敏感任务（如 `04_vehicle_and_combat`、`05_multiplayer_sync_reconnect`） | 世界持续按真实时间推进；运行器用 `start_think` / `end_think` 记录推理等待区间，并通过 `attribute_gap` 将延迟归因为 `model_think` 或 `game_or_host` |

### 令牌与观测预算（默认值）

来源：`tools/playtest/schema.py` 与 `apps/mw-mcp/src/launch_opts.rs`。

- `max_input_tokens`：`200000`
- `max_output_tokens`：`32000`
- `max_steps`：`200`
- `max_elapsed_secs`：`600` 秒
- `max_screenshots`：`24`（按需截图或异常突发抓拍，禁止每回合强制贴图）
- `max_shot_edge`：`1280` 像素（校验范围 `64..=8192`）
- `max_obs_bytes`：`16384` 字节（超限时按 `audio_cues` → `ui_diff` 顺序裁剪并置 `truncated: true`）

命中任一上限时 `check_budget` 返回对应原因并停止回合。

## 证据包与报告解读

### 脱敏证据包结构

通过 `mw_evidence`（触发 `oracle.bundle`）或 `mw_report_export` 导出。默认限制为单目录最多 `64` 个文件、总容量 `32 MiB`、单文本文件 `8 MiB`：

- `manifest.json`：会话与剧本标识、`profile`、`clock_mode`、`sanitized: true`、`total_frames`、`total_anomalies` 及各文件相对路径引用。
- `oracle.jsonl`：旁路预言机事件，覆盖软锁（`stuck_movement`、`repeated_ui_no_op`、加载超时、死亡循环、邮箱停滞）、视觉异常（黑屏、单色帧、画面定格、闪烁）与遥测/崩溃事件。
- `replay.jsonl`：按固定步长（无头 `DT = 0.05s`）记录的确定性回放帧。
- `logs.txt`：脱敏后的日志片段。
- `frames/`：异常前后触发的截图突发环相对引用。

> 已知限制：`client/desktop/src/agent/oracle/ext.rs` 当前在 `oracle.bundle` 中固定写入 `ClockMode::ThinkPause`；后续对接实时时钟状态后将如实反映会话时钟。

### 反馈报告与草稿分诊（严禁自动发单）

使用 `tools/playtest/report.py` 生成本地报告与维护者审阅草稿：

```bash
python3 -B tools/playtest/report.py \
  --input /tmp/raw-findings.json \
  --out-dir /tmp/playtest-report \
  --parent-issue "#3638"
```

输出 `report.json`、`report.md` 与 `triage_draft.json`（含 `draft_only: true`、`auto_submit: false`、`requires_maintainer_review: true`）。问题按 `category + title + key_component` 的 64 位 FNV-1a 指纹（`pt-<16位十六进制>`）去重。`report.py` 禁止导入联网或子进程模块，绝不自动提交 Issue。

## 安全边界

1. **默认拒绝白名单**：`mw-mcp --mcp-role=player` 静态仅放行 `mw_batch`，并在 `mw_batch` 内部递归核验每一步，阻止嵌套 `mw_batch`、`mw_launch`、`mw_logs`、`mw_oracle_*`、`mw_audio_anomalies` 与 `agent.command`。
2. **目标模式锁定**：`player` 角色连接 `endpoint.json` 含 `"profile": "dev"` 或缺失 `profile` 的目标时，隐藏动态工具并拒绝全部动态调用。
3. **关作弊与反全知**：
   - 无头 `authentic` 强制 `cheats=false`，拒绝 `--creative`，隐藏并拒绝 `agent.command`、`agent.set_blocks`、`agent.spawn_actor`、`agent.blocks`、`agent.find`、`agent.actors`、`agent.drops`、`agent.goto`、`agent.action` 及 `agent.look(at)`。
   - 无头 `authentic` 的 `agent.state` 仅返回 `egocentric` 与环境摘要，不泄露原始 `player`、`target`、`target_actor`（无 `target_actor.id`）。
   - 桌面 `authentic` 额外禁用 `agent.interact` 与 `agent.look`，改用限速原语 `agent.look_delta`、`agent.hold`、`agent.widget_act`、`agent.drag`。
4. **导出路径边界**：`mw_report_export` 与 `report.py` 均拒绝绝对路径、`..` 目录穿越与符号链接逃逸。
5. **脱敏规则**：
   - 本机用户主目录（`/Users/...`、`/home/...`、`C:\Users\...`）统一脱敏为 `<HOME>`（无头回放参数中路径前缀脱敏为 `<path>`）。
   - `probe_token`、`auth_token`、`token`、`authorization`、`api_key`、`password`、`secret` 及 `Bearer`/`Basic` 认证头统一脱敏为 `<REDACTED>`（桌面预言机为 `<REDACTED_TOKEN>`）。
   - `probe_ext.rs` 在探针启动后立即将 `endpoint.json` 中的探针令牌登记至预言机脱敏表，防止令牌落入证据包。

## 全链路冒烟测试

仓库提供 `tools/playtest/smoke.py`（及单元测试封装 `tools/test_playtest_smoke.py`），实测覆盖：

1. `authentic` 拒伪造矩阵（拒 `--creative`、`endpoint.json` 含 `profile="authentic"`、隐藏并拒绝全部作弊/全知命令与 `agent.look(at)`、`agent.state` 不泄露内部对象）。
2. `player` 角色隔离（真实 `mw-mcp --mcp-role=player` stdio，验证递归 `mw_batch` 拦截、隐藏 `oracle.*` 与 `audio.anomalies`、资源隔离、`dev` 端点拒绝转发）。
3. 无头 `authentic` 闭环与双次运行字节级一致的确定性 JSONL 回放。
4. 合成软锁/黑屏/错误日志旁路捕获隔离（`oracle` 可见、`player` 不可见）、`mw_report_export` 路径穿越拒绝及 `<HOME>`/令牌脱敏校验。

```bash
MW_MCP_BIN=/path/to/mw-mcp MW_AGENT_BIN=/path/to/mw-agent \
  python3 -B tools/playtest/smoke.py --out /tmp/playtest-smoke.json
```

## 平台与双后端验证矩阵

以下如实区分本单在开发机（macOS）已实测项与待 CI / 人工 / 夜间执行的未验证项：

| 验证项 | 平台 / 后端 | 状态 | 说明 |
| --- | --- | --- | --- |
| `mw-agent --playtest-profile authentic` 拒伪造、关作弊 (`cheats=false`)、确定性回放 | macOS（无头） | **已验证（通过）** | `cargo test --manifest-path client/Cargo.toml -p mw-agent --locked --test authentic`（4 passed, 0 failed, 30.28s）；`tools/playtest/smoke.py` 实测拒 `--creative`、拒 9 类禁用命令与 `agent.look(at)`、`agent.state` 无内部泄露、10 步闭环双次 `replay.jsonl` 字节级一致 |
| `mw-mcp --mcp-role=player\|oracle` 角色隔离、递归 `mw_batch`、资源隔离与脱敏 | macOS（stdio + 合成探针） | **已验证（通过）** | `tools/playtest/smoke.py` 实测 `player` 静态仅 `mw_batch`、递归拦截越权、隐藏 `oracle.*` 与 `audio.anomalies`、拒连 `dev` 端点、`resources/read` 隔离、`oracle` 捕获合成软锁/黑屏/错误日志、`mw_report_export` 拒 `../escape.json`、`<HOME>` 与 `<REDACTED>` 脱敏通过 |
| `tools/playtest` 剧本、画像、预算、增量观测与报告流水线单测 | macOS（Python 3.13） | **已验证（通过）** | `python3 -B -m unittest -v tools/test_playtest_smoke.py tools/test_playtest.py`（12 passed, 0 failed） |
| 桌面 `--playtest --backend=wgpu` 与 `--backend=metal` 实拍截图一致性对照 | macOS（双后端真机） | **未验证** | `client/metal/src/surface/readback.rs` 已提供 `readback_rgba` 与 `write_png`；本单未构建/运行完整 `mw-desktop` 窗口，待夜间或人工真机对照 |
| 桌面真实 UI 闭环（标题 → 建档 → 加载 → 游玩 → 暂停 → 存档 → 退出） | macOS / Linux / Windows | **未验证** | 本单仅以无头 `agent.*` 脚本验证闭环语义，桌面窗口闭环待真机人工/夜间验收 |
| CI 无头基线回归（Linux / Windows） | Linux / Windows（无头） | **未验证** | 待 PR 与每日主干 CI 在多平台跑通 |
| Vulkan / DX12 真机画面与音频异常采集 | Linux Vulkan / Windows DX12 | **未验证** | 按 `ROADMAP.md` 留待真机人工或夜间任务验收 |
| 双客户端联机真实时间同步（强制 `realtime`） | 本机/跨机双客户端 | **未验证** | 待启动 `mw-network` 与双桌面客户端人工验收 |
