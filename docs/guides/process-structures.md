# 接入加工类多方块结构

本文说明如何用通用的工艺结构宿主（`mw_mod_machine::ProcessSite`）接入一座新的加工类多方块。

## 依赖方向

```
mw-world
  ↑
mw-structure       （蓝图 JSON、按编号的口位、缺错报告）
  ↑
mw-mod-machine     （ProcessSite：成形启用工位、散架暂停、口位搬运、存档）
  ↑
mw-factory-host    （蓝图清单、世界事件、存档域 workshop_process_sites、窗口数据）
  ↑
mw-play / mw-network / client/desktop
```

- 控制器与口位之间的物品、流体搬运挂在 `PowerClient::deliver` 上，按整数游戏毫秒每 `PROCESS_PERIOD_MS`（100 ms）搬运一次，先查容量再扣源端并写目标端，确保每批货只归属一处。
- 能量口通过 `Factory::set_extra_terminals_group("process", ...)` 注册为额外电网端子，不会覆盖窑和冶炼炉的端子。
- 散架时控制器通过 `Machine::set_held(true)` 暂停，不删除机器，保留在制批次、输出预留、输入输出缓冲、液槽和耗材缓冲；补齐后自动恢复。
- 区块卸载时依赖 `StructureSite::view(world)` 与机器驻留机制，已成形结构继续运转。

## 三步接入一座新结构

1. **一个蓝图文件**：在 `crates/mw-structure/src/<主题>_blueprint.rs` 编写蓝图 JSON（导出编号、控制器方块名与 `*_blueprint_json()`），并在 `crates/mw-structure/src/lib.rs` 声明模块。
   - 多路同类口位用可选字段 `"index"` 编号（从 0 起，默认 0），例如两路流体入口分别写 `"port":"fluid_in","index":0` 与 `"port":"fluid_in","index":1`。
   - 可选端口与可选外壳写 `"optional":true`。
   - 可伸缩段用 `"telescope": {"step":[...],"min":...,"max":...,"cells":[...],"tail":[...]}`。
2. **一个规则模块**：在 `crates/mw-mod-machine/src/process_site/<主题>.rs`（或直接导出一个 `ProcessSpec` 常量）定义：
   - `blueprint_id`：与蓝图 `id` 一致；
   - `controller_block`：控制器方块名（带 `base:`）；
   - `station_block`：复用的现有工场工位方块名（如 `"base:press"`），控制器直接复用该工位配方，无需重复抄写；
   - `default_kind`：默认档位、物品缓冲容量及按编号对应的液槽容量（`tanks_in` / `tanks_out` 下标即流体口编号）；
   - `supply_item` / `supply_per_batch`：可选耗材物品键与每批消耗件数（0 表示仅作缓冲与展示）；
   - `cap: fn(segments: u32) -> ProcessCap`：伸缩层数到工位数 `slots`、并批数 `bulk`、提速百分比 `haste_pct` 和可选档位 `tier` 的映射函数。
3. **一行登记**：
   - 在 `crates/mw-mod-machine/src/process_site/specs.rs` 的 `PROCESS_SPECS` 数组中追加一行。
   - 在 `crates/mw-factory-host/src/blueprints.rs` 的 `structure_blueprints` 中追加一行装入蓝图 JSON。
   - 若引入新控制器方块，按 [数据装配指南](content-registration.md) 在 `crates/mw-content/src/<主题>_items.rs` 登记并在 `lib.rs` 的 `whole_machine_topics!` 末尾追加一行，保证生存模式下从矿石可合成。

`Workshop::with_catalog` 会自动为 `PROCESS_SPECS` 里的每个控制器登记机器规格并复用对应工位的配方表；`FactoryState` 会自动驱动结构事件、口位搬运、存档域 `workshop_process_sites` 与窗口附加信息。

## 窗口与存档

- **从未成形且无库存/批次**：右键控制器返回 `PlanSheet`（分层俯视图 + 缺错数量 + 坐标清单）。
- **已成形，或曾成形后散架**：右键控制器返回 `MachineWindow`，附带 `ProcessWindow`（层数、工位数、停工原因、缺错块坐标清单、各口位内容），同时保留物品输入/输出格与配方按钮。
- **存档域**：
  - `factory_structures`：成形结构的控制器位置、朝向、层数；
  - `machines`：控制器与各口位的物品、流体、在制批次、预留和能量计数；
  - `workshop_process_sites`：成形状态、是否曾成形、层数、耗材缓冲、已扣批序与口位坐标列表。

## 最小样例

样例结构（#6051）见：

- 蓝图：[process_sample_blueprint.rs](../../crates/mw-structure/src/process_sample_blueprint.rs)（`base:process_sample`，3 至 7 层伸缩，含物品入/出、流体入 #0/#1、流体出 #0、能量口、耗材口）
- 规则：`crates/mw-mod-machine/src/process_site/specs.rs` 中的 `SAMPLE_SPEC`（复用 `base:press`，3..=7 层给 1..=5 个工位、0%..=40% 提速）
- 物品：[process_sample_items.rs](../../crates/mw-content/src/process_sample_items.rs)（`base:process_sample_ctrl`，由 `shell_t1` + `iron_plate` 合成）
- 集成测试：[process_site.rs](../../crates/mw-factory-host/tests/process_site.rs)
- 无头键鼠自查：`MW_AUDIT_ONLY=process_sample mw-game --audit <目录>`
