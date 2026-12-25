# 决策 0016 · 纯底座四幕主线与内置双额外维度契约

**状态**　已采纳（关联父单 #4366、本单 #4367；遵循[决策 0003](0003-native-client.md)、[决策 0006](0006-foundation.md)、[决策 0007](0007-platform-and-dlc.md)）。

## 一、背景与动机

在[决策 0007](0007-platform-and-dlc.md)确立“先搭底座、工业工厂作为大型玩法包”的定位后，纯底座（`PackSelection::sandbox_only()` / `packs: Some(vec![])`，不启用任何可选玩法包）仍缺少一条从自然采集起步、跨越危险维度、挑战终境首领并落盘通关结算的完整主线闭环。

同时，[多维度设计](../design/foundation/dimensions.md)第 6 节原本约束底座自身不提供换维玩法。为了使纯底座具备独立可通关的游戏闭环，且绝不向底座引入工业、战斗、远行等可选玩法包依赖，本决策冻结纯底座四幕主线的唯一规则源、稳定标识、数值契约与依赖边界。

## 二、核心决策

### 1. 独立纯规则包 `crates/mw-mainline`

- 仅依赖 `mw-coord`、`serde`、`serde_json`；不含世界状态、网络、图形、线程或墙钟调用。
- 严格启用 `#![forbid(unsafe_code)]` 与 `#![warn(missing_docs)]`，全部公开项带中文 `///` 说明，不得加入文档欠账清单。
- 所有世界坐标使用 64 位 `mw_coord::Coord`，禁止在正式代码与测试中使用 `i32` 表示世界坐标。
- 所有时间判定（传送门防乒乓冷却、晶柱回血周期、首领攻击前摇与冷却、首次通关耗时）只消费整数毫秒游戏时钟。
- 单机（`mw-local-host` 进程内权威服务）与联机（`mw-network` 独立服务端）共用同一权威规则与 `authority-mainline` 账本，客户端只读渲染权威快照。

### 2. 内置双额外维度（与玩法包维度并存）

| 维度标识 | 生成预设 | 用途 |
| --- | --- | --- |
| `base:overworld` | 既有主世界预设 | 第一幕采矿装备、裂隙门搭建、第三幕地下终境圣所 |
| `base:cinder_rift` | `cinder_rift` | 第二幕炽隙维度，高热裂隙地貌与 `base:rift_sentinel` |
| `base:void_sanctum` | `void_sanctum` | 第四幕终境虚空竞技场，中央岛屿与 4 根护盾晶柱 |

远行舱、航段燃料、货运发射台与外域维度等玩法包扩展仍全部留在扩展点之后，底座不得依赖 `mw-voyage`、`mw-combat`、`mw-machine` 等任何可选玩法包。

### 3. 冻结标识清单

- **9 个方块**（须经 `register_mainline_blocks` 追加于 `mw_sandbox::enchant::register_enchant_blocks` 之后，禁止改动既有基础方块顺序）：
  `base:ore_deep_crystal`（tier 3）、`base:rift_stone`（tier 4）、`base:cinder_portal`、`base:sanctum_brick`、`base:sanctum_pedestal`、`base:sanctum_pedestal_lit`、`base:sanctum_portal`、`base:sanctum_crystal`、`base:return_portal`。
- **14 个物品**（须置于 `THEMES` 末尾的 `mainline` 主题，避免旧编号偏移）：
  `deep_crystal`、`crystal_pick`（tier 4）、`crystal_sword`、`crystal_helmet`、`crystal_chestplate`、`crystal_leggings`、`crystal_boots`、`rift_stone`、`rift_igniter`（`1 iron_ingot + 1 deep_crystal`）、`cinder_shard`、`rift_dust`、`sanctum_locator`（`1 cinder_shard + 1 rift_dust`）、`sanctum_key`（`1 cinder_shard + 1 deep_crystal + 1 rift_dust`）、`sanctum_trophy`。
- **2 个底座实体**：`base:rift_sentinel`（HP 40，掉落 `cinder_shard` 与 `rift_dust`）、`base:sanctum_warden`（HP 200）。
- **武器伤害表**：`ToolKind` 仅包含采集工具，`crystal_sword` 按物品键由 `mw_mainline::melee_damage` 解析（深晶剑 10、铁剑 7、青铜/铜剑 6、石剑与深晶镐 5、木剑 4、空手 1）。

### 4. 四幕流程与关键规则

1. **第一幕（深晶武装）**：在主世界 `y <= 24` 开采 `base:ore_deep_crystal`，制作深晶工具/剑/防具，并于深层岩壁（`LAKE_TOP = 14` 邻近）采集至少 10 块 `base:rift_stone`。
2. **第二幕（炽隙征途）**：搭建 `4×5` 竖直裂隙门（支持 X-Y 与 Z-Y 双朝向，4 个角点可选，至少 10 块 `base:rift_stone`，内部 `2×3` 为空气或已激活门面），用 `rift_igniter` 点燃后踏入 `base:cinder_rift`；击败 `base:rift_sentinel` 收集 `cinder_shard` 与 `rift_dust`。
3. **第三幕（圣所启封）**：合成并使用 `sanctum_locator` 获取由世界种子 `i64` 确定性计算的圣所锚点方位与距离（距原点水平距离严格在 `256..=512` 格，`y = 24`，`11×11` 密室高 `y = 24..=32`）；进入圣所后用 `sanctum_key` 依次点亮 `(±2, 0)`、`(0, ±2)` 共 4 座门座，全亮开启中央 `3×3` `base:sanctum_portal`。
4. **第四幕（界核终战与归途结算）**：首次踏入 `base:void_sanctum` 生成 1 只 `base:sanctum_warden`（HP 200）与 4 根 `base:sanctum_crystal`（半径 12、`y = 68`）。任意晶柱存活期间首领获得 **75% 减伤**（`max(1, (raw * 25 + 99) / 100)`）并每 `1000 ms` 回复 `+2 HP`（上限 200）；破盾或半血进入二阶段强化（攻击前摇 `600 → 400 ms`，冷却 `1800 → 1200 ms`，伤害 `6 → 10`）。击杀首领同拍幂等写入 `authority-mainline`、发放唯一 `sanctum_trophy` 并开启中央 `3×3` `base:return_portal`；踏入归途星门幂等记录通关（`cleared`、`clear_count`、`clear_ms`）并通知客户端展示结算与致谢页（复用 `CreditsPage`）。

### 5. 存档键与客户端只读快照

- 存档域名：`authority-mainline`，版本化 JSON（`version = 1`），启用严格未知字段拒绝与位掩码/不变量校验。
- 客户端只读快照 `MainlineHudSnapshot` 固定最小字段：`act`、`sanctum_hint`、`pedestals_lit`、`boss_active`、`boss_hp`、`boss_max_hp`、`crystals_alive`、`victory`；通关结算页另读取只读 `MainlineVictorySummary`（`clear_ms`、`death_count`、`clear_count`）。
- 传送门踏入防乒乓冷却默认 `PORTAL_COOLDOWN_MS = 1500`，往返保持 `DimGate` 的 `dim_epoch` 递增语义。

## 三、架构约束与后续接入注意

1. **编号冻结**：`crates/mw-sandbox` 的基础方块与主题顺序已有回归断言，新方块与 `mainline` 主题只允许末尾追加。
2. **映射陷阱**：`mapping.rs` 会剥离 `_lit` 后缀，`base:sanctum_pedestal_lit` 必须同时设为 `UNBREAKABLE` 并加入 `NO_DROP_BLOCKS`；三类传送门设为 `UNBREAKABLE` 以保证 `replaceable == false`。
3. **`mw-worldgen` 分层**：保持 `mw-worldgen` 仅依赖 `mw-fluidfield` 与 `mw-world`，B3 须通过参数结构体注入主线方块 ID 与圣所锚点，禁止反向依赖 `mw-sandbox` 或 `mw-mainline`。
4. **纯底座战斗解锁**：B4 须将底座所需的最小敌怪生成/位姿/移除辅助从 `#[cfg(feature = "combat")]` 门控中解耦，并在 `exec_attack.rs` 优先拦截底座主线敌怪与晶柱受击。
5. **非阻塞并存**：纯底座双维度自动挂载不得依赖 `voyage::open_far` 或任何玩法包方块。
